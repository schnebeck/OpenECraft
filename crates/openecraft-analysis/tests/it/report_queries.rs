use openecraft_analysis::reports::builtin;
use openecraft_core::ext::Report;
use openecraft_core::model::Project;
use std::sync::Arc;
use openecraft_core::analysis::{Analysis, QueryDb};
use openecraft_core::model::{ReportId, ReportKind};
use openecraft_core::report_queries::Area;
use openecraft_i18n::{with_lang, Lang};

fn analysis(prj: &Project, cache: &mut QueryDb, reports: &[Report]) -> Analysis {
    let mut an = cache.analyse(prj);
    an.set_reports(reports.iter().cloned());
    an
}

fn example(key: &str) -> Project {
    (openecraft_core::sample::EXAMPLES.iter().find(|e| e.key == key).unwrap().build)()
}

const MIGRATED: [ReportKind; 2] = [ReportKind::RackElevation, ReportKind::PvStrings];

#[test]
fn a_report_that_declares_its_reads_is_kept_by_an_unrelated_edit_and_computed_again_by_its_own() {
    let reports = builtin();
    let mut prj = example("conveyor");
    let mut cache = QueryDb::default();
    let first = analysis(&prj, &mut cache, &reports);
    let before: Vec<_> = MIGRATED.iter().map(|k| first.report(&prj, *k).unwrap()).collect();
    assert_eq!(first.reports_computed(), 2);

    // A page and the project info are not read: same tables, nothing computed.
    prj.info.name.push('x');
    prj.pages[0].description.push('x');
    let second = analysis(&prj, &mut cache, &reports);
    for (k, old) in MIGRATED.iter().zip(&before) {
        assert!(Arc::ptr_eq(old, &second.report(&prj, *k).unwrap()), "{k:?}");
    }
    assert_eq!(second.reports_computed(), 2);

    // The layout is read: computed again; tables that come out equal stay the same.
    prj.layout.wire_reserve += 1.0;
    let third = analysis(&prj, &mut cache, &reports);
    for (k, old) in MIGRATED.iter().zip(&before) {
        assert!(Arc::ptr_eq(old, &third.report(&prj, *k).unwrap()), "{k:?}");
    }
    assert_eq!(third.reports_computed(), 4);

    // The parts are read too.
    prj.parts.push(Default::default());
    let fourth = analysis(&prj, &mut cache, &reports);
    fourth.report(&prj, ReportKind::PvStrings).unwrap();
    assert_eq!(fourth.reports_computed(), 5);
}

#[test]
fn a_change_of_the_layout_changes_the_table() {
    let reports = builtin();
    let mut prj = example("conveyor");
    let mut cache = QueryDb::default();
    let before = analysis(&prj, &mut cache, &reports).report(&prj, ReportKind::RackElevation).unwrap();
    assert!(before.rows.is_empty(), "the example has no rack");
    prj.layout.enclosures.clear();
    prj.layout.enclosures.push(Default::default());
    prj.layout.enclosures[0].build.system = openecraft_core::panel::rack::RACK_SYSTEM.into();
    let after = analysis(&prj, &mut cache, &reports).report(&prj, ReportKind::RackElevation).unwrap();
    assert!(!after.rows.is_empty());
}

#[test]
fn wrapped_reports_equal_the_direct_run_on_the_examples() {
    let reports = builtin();
    for e in openecraft_core::sample::EXAMPLES {
        let prj = (e.build)();
        let an = analysis(&prj, &mut QueryDb::default(), &reports);
        for r in &reports {
            let direct = (r.run)(&prj, &an).unwrap_or_default();
            assert_eq!(*an.report(&prj, ReportId::new(&r.name)).unwrap(), direct, "{} in {}", r.name, e.key);
        }
    }
}

#[test]
fn a_wrapped_report_is_computed_again_with_every_analysis() {
    let reports = builtin();
    let prj = example("conveyor");
    let mut cache = QueryDb::default();
    let (first, second) = (analysis(&prj, &mut cache, &reports), analysis(&prj, &mut cache, &reports));
    let revisions = ReportId::new(ReportKind::RevisionOverview.name());
    let a = first.report(&prj, revisions).unwrap();
    let b = second.report(&prj, revisions).unwrap();
    assert_eq!(a, b);
    // Computed again, but an equal table stays the same one (early cut-off).
    assert!(Arc::ptr_eq(&a, &b));
    assert_eq!(second.reports_computed(), 2);
}

#[test]
fn a_switch_of_the_language_computes_the_reports_again() {
    let reports = builtin();
    let prj = example("conveyor");
    let an = with_lang(Lang::En, || analysis(&prj, &mut QueryDb::default(), &reports));
    let ask = |lang| with_lang(lang, || an.report(&prj, ReportKind::PvStrings).unwrap());
    let (en, de) = (ask(Lang::En), ask(Lang::De));
    assert_ne!(en.rows, de.rows);
    assert!(Arc::ptr_eq(&de, &ask(Lang::De)));
    assert_eq!(an.reports_computed(), 2);
}

#[test]
fn a_report_asked_for_by_a_report_does_not_lock_up() {
    let mut reports = builtin();
    let inner = reports[0].name.clone();
    let asked = inner.clone();
    reports.push(Report {
        name: "outer".into(),
        title: openecraft_core::params::Text::Borrowed("Outer"),
        keywords: Vec::new(),
        run: Arc::new(move |prj, an| Ok((*an.report(prj, ReportId::new(&asked)).unwrap()).clone())),
        reads: None,
        areas: Vec::new(),
        stamp: None,
        key: None,
    });
    let prj = example("conveyor");
    let an = analysis(&prj, &mut QueryDb::default(), &reports);
    assert_eq!(*an.report(&prj, ReportId::new("outer")).unwrap(), *an.report(&prj, ReportId::new(&inner)).unwrap());
}

const DIAGRAMS: [ReportKind; 3] = [ReportKind::TerminalDiagram, ReportKind::PotentialList, ReportKind::ConnectionList];

/// An example with strips: the terminal diagram has rows.
fn with_strips() -> (&'static str, Project) {
    let e = openecraft_core::sample::EXAMPLES
        .iter()
        .find(|e| {
            let prj = (e.build)();
            let an = analysis(&prj, &mut QueryDb::default(), &builtin());
            !an.report(&prj, ReportKind::TerminalDiagram).unwrap().rows.is_empty() && !an.report(&prj, ReportKind::DeviceConnections).unwrap().rows.is_empty()
        })
        .expect("an example with terminal strips");
    (e.key, (e.build)())
}

#[test]
fn the_diagram_reports_declare_their_reads_and_are_kept_by_what_they_do_not_read() {
    let reports = builtin();
    for k in DIAGRAMS {
        assert!(reports.iter().find(|r| r.name == k.name()).unwrap().reads.is_some(), "{k:?} declares its reads");
    }
    let (_, mut prj) = with_strips();
    let mut cache = QueryDb::default();
    let first = analysis(&prj, &mut cache, &reports);
    let before: Vec<_> = DIAGRAMS.iter().map(|k| first.report(&prj, *k).unwrap()).collect();
    assert_eq!(first.reports_computed(), 3);

    // The info, the revisions, the report blocks and the counter of ids are not read; neither is
    // another analysis of the same project.
    prj.info.name.push('x');
    prj.revisions.push(Default::default());
    prj.report_blocks.push(Default::default());
    prj.next_id += 10;
    for _ in 0..2 {
        let an = analysis(&prj, &mut cache, &reports);
        for (k, old) in DIAGRAMS.iter().zip(&before) {
            assert!(Arc::ptr_eq(old, &an.report(&prj, *k).unwrap()), "{k:?}");
        }
        assert_eq!(an.reports_computed(), 3);
        assert!(an.reports_undeclared().is_empty());
    }

    // A page is read by all three.
    prj.pages[0].description.push('x');
    let an = analysis(&prj, &mut cache, &reports);
    for k in DIAGRAMS {
        an.report(&prj, k).unwrap();
    }
    assert_eq!(an.reports_computed(), 6);

    // The project outside the pages (the strips with their spares) is read by the diagram.
    let strip = openecraft_core::strips::strip_tags(&prj).into_iter().next().expect("a strip");
    prj.strips.entry(strip.clone()).or_default().spares += 3;
    let an = analysis(&prj, &mut cache, &reports);
    let diagram = an.report(&prj, ReportKind::TerminalDiagram).unwrap();
    assert_ne!(diagram.rows, before[0].rows, "the diagram shows the spares");
    assert_eq!(an.reports_computed(), 7, "only the report that was asked for ran");
    assert!(an.reports_undeclared().is_empty());
}

#[test]
fn a_change_of_the_connections_recomputes_the_reports_that_read_them() {
    let reports = builtin();
    let (_, mut prj) = with_strips();
    let mut cache = QueryDb::default();
    let first = analysis(&prj, &mut cache, &reports);
    let before = first.report(&prj, ReportKind::DeviceConnections).unwrap();
    // A wire that connects two pins changes the connections and the table of the device connections.
    let page = prj.pages.iter().position(|p| p.wires.len() > 1).expect("a page with wires");
    prj.pages[page].wires.pop();
    let an = analysis(&prj, &mut cache, &reports);
    let after = an.report(&prj, ReportKind::DeviceConnections).unwrap();
    assert_eq!(an.reports_computed(), 2);
    assert_ne!(before.rows, after.rows);
    assert_eq!(*after, (reports.iter().find(|r| r.name == ReportKind::DeviceConnections.name()).unwrap().run)(&prj, &an).unwrap());
}

/// A report that counts the connections, declaring `areas`.
fn counting(name: &str, areas: Vec<openecraft_core::report_queries::Area>) -> Report {
    use openecraft_core::table::Table;
    Report {
        name: name.into(),
        title: openecraft_core::params::Text::Borrowed("Counting"),
        keywords: Vec::new(),
        run: Arc::new(|_, an| Ok(Table { rows: vec![vec![an.connections.len().to_string()]], ..Default::default() })),
        reads: Some(Arc::new(|rd| Ok(Table { rows: vec![vec![rd.connections().len().to_string()]], ..Default::default() }))),
        areas,
        stamp: None,
        key: None,
    }
}

#[test]
fn a_report_that_reads_an_area_it_did_not_declare_is_never_stale_even_when_another_report_synced_it() {
    use openecraft_core::report_queries::Area;
    let mut reports = builtin();
    reports.push(counting("wrong", vec![Area::Layout]));
    let (_, mut prj) = with_strips();
    let mut cache = QueryDb::default();
    let first = analysis(&prj, &mut cache, &reports);
    // Another report syncs the connections first, so the read of "wrong" finds the input.
    first.report(&prj, ReportKind::DeviceConnections).unwrap();
    let before = first.report(&prj, ReportId::new("wrong")).unwrap();
    assert!(first.reports_undeclared().iter().any(|(n, a)| n == "wrong" && *a == Area::Connections));
    let page = prj.pages.iter().position(|p| p.wires.len() > 1).expect("a page with wires");
    prj.pages[page].wires.pop();
    let an = analysis(&prj, &mut cache, &reports);
    // Asked for alone after the edit: the table follows.
    let after = an.report(&prj, ReportId::new("wrong")).unwrap();
    assert_ne!(before.rows, after.rows);
    assert_eq!(*after, (reports.last().unwrap().run)(&prj, &an).unwrap());
    assert!(!an.reports_undeclared().is_empty());
}

#[test]
fn a_report_that_declares_reads_without_areas_is_computed_again_with_every_analysis() {
    use openecraft_core::table::Table;
    use std::sync::atomic::{AtomicUsize, Ordering};
    // Its function takes nothing from the reader: only the missing areas make every analysis a change.
    let runs = Arc::new(AtomicUsize::new(0));
    let counted = runs.clone();
    let mut reports = builtin();
    reports.push(Report {
        name: "no_areas".into(),
        title: openecraft_core::params::Text::Borrowed("No areas"),
        keywords: Vec::new(),
        run: Arc::new(|_, _| Ok(Table::default())),
        reads: Some(Arc::new(move |_| Ok(Table { rows: vec![vec![counted.fetch_add(1, Ordering::Relaxed).to_string()]], ..Default::default() }))),
        areas: Vec::new(),
        stamp: None,
        key: None,
    });
    let prj = example("conveyor");
    let mut cache = QueryDb::default();
    for n in 1..=3 {
        let an = analysis(&prj, &mut cache, &reports);
        an.report(&prj, ReportId::new("no_areas")).unwrap();
        an.report(&prj, ReportId::new("no_areas")).unwrap();
        assert_eq!((an.reports_computed(), runs.load(Ordering::Relaxed)), (n, n), "once for each analysis of the unchanged project");
        assert!(an.reports_undeclared().is_empty());
    }
}

#[test]
fn a_read_that_was_not_declared_is_named_once_however_often_it_happens() {
    use openecraft_core::report_queries::Area;
    let mut reports = builtin();
    reports.push(counting("wrong", vec![Area::Layout]));
    let prj = example("conveyor");
    let mut cache = QueryDb::default();
    for _ in 0..3 {
        let an = analysis(&prj, &mut cache, &reports);
        an.report(&prj, ReportId::new("wrong")).unwrap();
        assert_eq!(an.reports_undeclared(), [("wrong".to_string(), Area::Connections)]);
    }
}

/// The example with strips, its pages on a frame of its own with other columns than the default one.
pub fn with_frames() -> Project {
    let (_, mut prj) = with_strips();
    let mut frame = openecraft_core::frame::find(&prj, openecraft_core::frame::DEFAULT);
    (frame.name, frame.columns, frame.rows) = ("Plant 3x2".into(), 3, 2);
    prj.forms.frames.push(frame);
    prj.forms.default_frame = "Plant 3x2".into();
    for p in &mut prj.pages {
        p.frame.clear();
    }
    prj
}

#[test]
fn the_diagram_reports_place_their_cross_references_on_the_frames_of_the_project() {
    let reports = builtin();
    let mut prj = with_frames();
    let mut cache = QueryDb::default();
    let an = analysis(&prj, &mut cache, &reports);
    let (_, plain) = with_strips();
    let plain_an = analysis(&plain, &mut QueryDb::default(), &reports);
    for k in DIAGRAMS {
        let r = reports.iter().find(|r| r.name == k.name()).unwrap();
        let table = an.report(&prj, k).unwrap();
        assert_eq!(*table, (r.run)(&prj, &an).unwrap(), "{k:?}: the frame of the project, not the default one");
        if k != ReportKind::PotentialList {
            assert_ne!(table.rows, plain_an.report(&plain, k).unwrap().rows, "{k:?}: the columns of the frame show");
        }
    }
    assert!(an.reports_undeclared().is_empty());
    // A frame with other columns is a change of what they read.
    let computed = an.reports_computed();
    prj.forms.frames[0].columns = 5;
    let an = analysis(&prj, &mut cache, &reports);
    for k in DIAGRAMS {
        let r = reports.iter().find(|r| r.name == k.name()).unwrap();
        assert_eq!(*an.report(&prj, k).unwrap(), (r.run)(&prj, &an).unwrap(), "{k:?}");
    }
    assert_eq!(an.reports_computed(), computed + 3);
}

/// The demo with what only some projects have: structure identifiers that are not defined, a structure box, further
/// designations of a device, and tags of a cable, a harness and a panel item that no page has.
fn structured_project() -> Project {
    use openecraft_core::model::{harness::Harness, panel::PanelItem, structure::StructureBox};
    let mut prj = openecraft_core::sample::demo_project();
    prj.structures.define(openecraft_core::structure::Aspect::Function, "ZZFUNC", "Defined and unused");
    prj.structures.define_code("document", "ZZDOC", "A code", None);
    prj.pages[0].designation.insert("document".into(), "ZZUNDEFINED".into());
    prj.pages[0].structure_boxes.push(StructureBox::default());
    prj.devices.entry("=ZZBOX+ZZLOC-Q1".into()).or_default().values.insert(openecraft_core::structure::FURTHER_DESIGNATIONS.into(), "=ZZFURTHER-X1".into());
    prj.cables.push(openecraft_core::model::Cable { tag: "=ZZCABLE-W1".into(), ..Default::default() });
    prj.harnesses.push(Harness { tag: "=ZZHARNESS-W2".into(), ..Default::default() });
    let enclosure = prj.layout.enclosures.first_mut().expect("an enclosure");
    enclosure.items.push(PanelItem { tag: "=ZZPANEL-Q9".into(), ..Default::default() });
    prj
}

#[test]
fn the_structure_overview_declares_its_reads_and_equals_its_full_computation() {
    let reports = builtin();
    let r = reports.iter().find(|r| r.name == ReportKind::StructureOverview.name()).unwrap();
    assert!(r.reads.is_some() && r.areas == [Area::Pages, Area::Rest], "{:?}", r.areas);
    let mut projects: Vec<(String, Project)> = openecraft_core::sample::EXAMPLES.iter().map(|e| (e.key.to_string(), (e.build)())).collect();
    projects.extend([("demo".into(), openecraft_core::sample::demo_project()), ("structured".into(), structured_project()), ("bench".into(), openecraft_core::sample::bench_project(20, 1))]);
    let mut with_rows = 0;
    for (name, prj) in &projects {
        for lang in if name == "structured" { vec![Lang::En, Lang::De] } else { vec![Lang::En] } {
            with_lang(lang, || {
                let an = analysis(prj, &mut QueryDb::default(), &reports);
                let table = an.report(prj, ReportKind::StructureOverview).unwrap();
                assert_eq!(*table, (r.run)(prj, &an).unwrap(), "{name} in {lang:?}");
                assert!(an.reports_undeclared().is_empty(), "{name}: {:?}", an.reports_undeclared());
                with_rows += usize::from(!table.rows.is_empty());
            });
        }
    }
    assert!(with_rows > 2, "the overview has rows in some of the projects");
    let table = (r.run)(&structured_project(), &analysis(&structured_project(), &mut QueryDb::default(), &reports)).unwrap();
    for id in ["ZZFUNC", "ZZDOC", "ZZUNDEFINED", "ZZFURTHER", "ZZCABLE", "ZZHARNESS", "ZZPANEL"] {
        assert!(table.rows.iter().any(|row| row[1].contains(id)), "{id} in the overview");
    }
}

#[test]
fn the_structure_overview_is_kept_by_what_it_does_not_read_and_follows_what_it_reads() {
    let reports = builtin();
    let k = ReportKind::StructureOverview;
    let r = reports.iter().find(|r| r.name == k.name()).unwrap();
    let mut prj = structured_project();
    let mut cache = QueryDb::default();
    let first = analysis(&prj, &mut cache, &reports);
    let before = first.report(&prj, k).unwrap();
    assert_eq!(first.reports_computed(), 1);

    // The info, the revisions, the report blocks, the forms and the counter of ids are not read; neither is another
    // analysis of the same project.
    prj.info.name.push('x');
    prj.revisions.push(Default::default());
    prj.report_blocks.push(Default::default());
    prj.forms.default_title_block.push('x');
    prj.next_id += 10;
    for _ in 0..2 {
        let an = analysis(&prj, &mut cache, &reports);
        assert!(Arc::ptr_eq(&before, &an.report(&prj, k).unwrap()));
        assert_eq!(an.reports_computed(), 1);
        assert!(an.reports_undeclared().is_empty());
    }

    // Each edit of what it reads computes it again and changes the table.
    type Edit = (&'static str, fn(&mut Project));
    let edits: [Edit; 6] = [
        ("a description", |p| p.structures.define(openecraft_core::structure::Aspect::Function, "ZZFUNC", "Changed")),
        ("the code of a page", |p| { p.pages[1].designation.insert("document".into(), "ZZOTHER".into()); }),
        ("the tag of a cable", |p| p.cables.last_mut().unwrap().tag = "=ZZCABLE2-W1".into()),
        ("the tag of a panel item", |p| p.layout.enclosures[0].items.last_mut().unwrap().tag = "=ZZPANEL2-Q9".into()),
        ("a further designation", |p| { p.devices.get_mut("=ZZBOX+ZZLOC-Q1").unwrap().values.insert(openecraft_core::structure::FURTHER_DESIGNATIONS.into(), "=ZZFURTHER2-X1".into()); }),
        ("the tag of a symbol", |p| { p.pages.iter_mut().flat_map(|pg| pg.symbols.iter_mut()).find(|s| !s.tag.is_empty()).unwrap().tag = "=ZZSYMBOL-K1".into() }),
    ];
    let mut computed = 1;
    let mut last = before.clone();
    for (what, edit) in edits {
        edit(&mut prj);
        let an = analysis(&prj, &mut cache, &reports);
        let after = an.report(&prj, k).unwrap();
        computed += 1;
        assert_eq!(an.reports_computed(), computed, "{what}");
        assert_ne!(last.rows, after.rows, "{what}");
        assert_eq!(*after, (r.run)(&prj, &an).unwrap(), "{what}");
        assert!(an.reports_undeclared().is_empty(), "{what}: {:?}", an.reports_undeclared());
        last = after;
    }
}

#[test]
fn the_structure_overview_follows_the_language() {
    let reports = builtin();
    let prj = structured_project();
    let mut cache = QueryDb::default();
    let en = with_lang(Lang::En, || analysis(&prj, &mut cache, &reports).report(&prj, ReportKind::StructureOverview).unwrap());
    let de = with_lang(Lang::De, || analysis(&prj, &mut cache, &reports).report(&prj, ReportKind::StructureOverview).unwrap());
    assert_ne!(en.rows, de.rows);
}

#[test]
fn report_blocks_generated_with_one_analysis_take_the_tables_of_the_project_it_was_built_from() {
    use openecraft_core::model::report_blocks::ReportBlock;
    let reports = builtin();
    let (_, mut prj) = with_strips();
    for (name, kind) in [("DC", ReportKind::DeviceConnections), ("TD", ReportKind::TerminalDiagram)] {
        prj.report_blocks.push(ReportBlock { name: name.into(), kind: kind.into(), per_group: true, auto: true, ..Default::default() });
    }
    openecraft_core::report_blocks::generate_all_with(&mut prj, reports.clone()).unwrap();
    // The pages of the device connections go before the schematics, and one of them is gone.
    let of = |p: &openecraft_core::model::Page, b: &str| p.report.as_ref().is_some_and(|r| r.block == b);
    let mut dc: Vec<_> = prj.pages.iter().filter(|p| of(p, "DC")).cloned().collect();
    assert!(dc.len() > 1, "a page for every device, {}", dc.len());
    prj.pages.retain(|p| !of(p, "DC"));
    dc.remove(0);
    prj.pages.splice(0..0, dc);
    let mut cache = QueryDb::default();
    let an = analysis(&prj, &mut cache, &reports);
    let before = prj.clone();
    // Following the project inserts the page again in front of the pages the connections point at.
    assert_eq!(openecraft_core::report_blocks::follow(&mut prj, &an), 1);
    assert_eq!(prj.pages.len(), before.pages.len() + 1);
    assert_eq!(an.reports_computed(), 2, "each table once, before the first block changed the pages");
    let td = reports.iter().find(|r| r.name == ReportKind::TerminalDiagram.name()).unwrap();
    assert_eq!(*an.report(&prj, ReportKind::TerminalDiagram).unwrap(), (td.run)(&before, &an).unwrap());
    assert_eq!(an.reports_computed(), 2);
}

#[test]
fn two_blocks_of_one_report_compute_its_table_once() {
    use openecraft_core::model::report_blocks::ReportBlock;
    let reports = builtin();
    let (_, mut prj) = with_strips();
    for name in ["TD 1", "TD 2"] {
        prj.report_blocks.push(ReportBlock { name: name.into(), kind: ReportKind::TerminalDiagram.into(), auto: true, ..Default::default() });
    }
    let an = analysis(&prj, &mut QueryDb::default(), &reports);
    assert_eq!(openecraft_core::report_blocks::follow(&mut prj, &an), 2);
    assert_eq!(an.reports_computed(), 1);
}

/// The reports of the third batch of E3 that declare their reads (`reads_everything.txt`).
const E3_REPORTS: [ReportKind; 2] = [ReportKind::ElectroFluid, ReportKind::PotentialList];

/// The first example in which the table of `k` has rows.
fn example_with_rows(k: ReportKind) -> Project {
    let e = openecraft_core::sample::EXAMPLES
        .iter()
        .find(|e| {
            let prj = (e.build)();
            !analysis(&prj, &mut QueryDb::default(), &builtin()).report(&prj, k).unwrap().rows.is_empty()
        })
        .unwrap_or_else(|| panic!("an example with rows in {k:?}"));
    (e.build)()
}

#[test]
fn the_fluid_and_potential_reports_equal_their_full_computation() {
    let reports = builtin();
    let mut projects = vec![("demo", openecraft_core::sample::demo_project()), ("bench", openecraft_core::sample::bench_project(30, 1))];
    projects.extend(E3_REPORTS.map(|k| (k.name(), example_with_rows(k))));
    let mut with_rows = Vec::new();
    for (name, prj) in &projects {
        let an = analysis(prj, &mut QueryDb::default(), &reports);
        for k in E3_REPORTS {
            let r = reports.iter().find(|r| r.name == k.name()).unwrap();
            assert!(r.reads.is_some() && !r.areas.is_empty(), "{k:?} declares its reads");
            let table = an.report(prj, k).unwrap();
            assert_eq!(*table, (r.run)(prj, &an).unwrap(), "{k:?} in {name}");
            if !table.rows.is_empty() {
                with_rows.push(k);
            }
        }
        assert!(an.reports_undeclared().is_empty(), "{name}: {:?}", an.reports_undeclared());
    }
    for k in E3_REPORTS {
        assert!(with_rows.contains(&k), "{k:?} has rows in one of the projects");
    }
    let bench = analysis(&projects[1].1, &mut QueryDb::default(), &reports);
    assert!(!bench.report(&projects[1].1, ReportKind::PotentialList).unwrap().rows.is_empty(), "the potential list has rows in the benchmark project");
}

/// An edit of what `k` reads outside the pages (the project without them) that changes its table.
fn edit_own_area(k: ReportKind, prj: &mut Project, table: &openecraft_core::table::Table) {
    match k {
        ReportKind::ElectroFluid => prj.fluid.links.entry(table.rows[0][0].as_str().into()).or_default().push("-X999".into()),
        ReportKind::PotentialList => {
            let name = table.rows[0][0].clone();
            match prj.potentials.iter_mut().find(|p| p.name == name) {
                Some(p) => p.voltage = "999 V".into(),
                None => prj.potentials.push(openecraft_core::model::potentials::PotentialDef { name, voltage: "999 V".into(), ..Default::default() }),
            }
        }
        _ => unreachable!(),
    }
}

#[test]
fn the_fluid_and_potential_reports_are_kept_by_what_they_do_not_read_and_follow_what_they_read() {
    let reports = builtin();
    for k in E3_REPORTS {
        let r = reports.iter().find(|r| r.name == k.name()).unwrap();
        let mut prj = example_with_rows(k);
        let mut cache = QueryDb::default();
        let first = analysis(&prj, &mut cache, &reports);
        let before = first.report(&prj, k).unwrap();
        assert_eq!(first.reports_computed(), 1);

        // The info, the revisions, the report blocks and the counter of ids are not read.
        prj.info.name.push('x');
        prj.revisions.push(Default::default());
        prj.report_blocks.push(Default::default());
        prj.next_id += 10;
        let an = analysis(&prj, &mut cache, &reports);
        assert!(Arc::ptr_eq(&before, &an.report(&prj, k).unwrap()), "{k:?}");
        assert_eq!(an.reports_computed(), 1, "{k:?}");

        // A page is read.
        prj.pages[0].description.push('x');
        let an = analysis(&prj, &mut cache, &reports);
        an.report(&prj, k).unwrap();
        assert_eq!(an.reports_computed(), 2, "{k:?}");

        // So is the project outside the pages: the table changes.
        edit_own_area(k, &mut prj, &before);
        let an = analysis(&prj, &mut cache, &reports);
        let after = an.report(&prj, k).unwrap();
        assert_eq!(an.reports_computed(), 3, "{k:?}");
        assert_ne!(before.rows, after.rows, "{k:?}");
        assert_eq!(*after, (r.run)(&prj, &an).unwrap(), "{k:?}");
        assert!(an.reports_undeclared().is_empty(), "{k:?}: {:?}", an.reports_undeclared());
    }
}

fn same_as_the_function(prj: &Project, an: &Analysis, reports: &[Report], kinds: &[ReportKind], on: &str) {
    for k in kinds {
        let r = reports.iter().find(|r| r.name == k.name()).unwrap();
        assert_eq!(*an.report(prj, *k).unwrap(), (r.run)(prj, an).unwrap(), "{k:?} on {on}");
    }
    assert!(an.reports_undeclared().is_empty(), "{on}: {:?}", an.reports_undeclared());
}

#[test]
fn the_device_list_declares_its_reads_and_gives_the_table_of_its_function() {
    let reports = builtin();
    let r = reports.iter().find(|r| r.name == ReportKind::DeviceList.name()).unwrap();
    assert!(r.reads.is_some() && !r.areas.is_empty(), "the device list declares its reads");
    let mut projects = vec![("demo".to_string(), openecraft_core::sample::demo_project()), ("bench".to_string(), openecraft_core::sample::bench_project(60, 2026))];
    projects.extend(openecraft_core::sample::EXAMPLES.iter().map(|e| (e.key.to_string(), (e.build)())));
    projects.push(("frames".to_string(), with_frames()));
    for (on, prj) in &projects {
        let an = analysis(prj, &mut QueryDb::default(), &reports);
        same_as_the_function(prj, &an, &reports, &[ReportKind::DeviceList], on);
    }
}

/// The reports that run from a definition shipped with the program (`report_def::shipped`).
const SHIPPED: [ReportKind; 11] = [
    ReportKind::PlcAssignment,
    ReportKind::TubingList,
    ReportKind::PctLoops,
    ReportKind::TerminalConnections,
    ReportKind::PinConnections,
    ReportKind::DeviceConnections,
    ReportKind::CableConnections,
    ReportKind::TerminalStripOverview,
    ReportKind::TerminalLineup,
    ReportKind::RoutingList,
    ReportKind::BundleList,
];

#[test]
fn the_shipped_definitions_are_kept_by_what_they_do_not_read_and_follow_what_they_read() {
    let reports = builtin();
    for k in SHIPPED {
        let mut prj = example_with_rows(k);
        let mut cache = QueryDb::default();
        let first = analysis(&prj, &mut cache, &reports);
        let before = first.report(&prj, k).unwrap();
        assert!(!before.failed && first.reports_computed() == 1, "{k:?}");
        same_as_the_function(&prj, &first, &reports, &[k], "its example");

        // The revisions, the report blocks and the counter of ids are not read.
        prj.revisions.push(Default::default());
        prj.report_blocks.push(Default::default());
        prj.next_id += 10;
        let an = analysis(&prj, &mut cache, &reports);
        assert!(Arc::ptr_eq(&before, &an.report(&prj, k).unwrap()), "{k:?}");
        assert_eq!(an.reports_computed(), 1, "{k:?}");

        match k {
            ReportKind::PlcAssignment | ReportKind::TerminalConnections | ReportKind::PinConnections | ReportKind::DeviceConnections => {
                let (page, id) = before.targets[0].unwrap();
                prj.pages[page].symbols.iter_mut().find(|s| s.id == id).unwrap().tag.push('9');
            }
            ReportKind::TubingList => prj.pages.iter_mut().flat_map(|p| p.wires.iter_mut()).for_each(|w| w.cross_section = "99 mm".into()),
            ReportKind::CableConnections => prj.cables.iter_mut().for_each(|c| c.length += 1.5),
            ReportKind::TerminalStripOverview | ReportKind::TerminalLineup => prj.strips.entry(before.rows[0][0].clone()).or_default().spares += 3,
            ReportKind::RoutingList => prj.layout.enclosures.iter_mut().for_each(|e| e.name.push('9')),
            // The devices are no longer placed: their routes and bundles are gone.
            ReportKind::BundleList => prj.pages.iter_mut().flat_map(|p| p.symbols.iter_mut()).for_each(|s| s.tag.push('9')),
            _ => prj.pct_loops.push(openecraft_core::process::PctLoop { name: "E5".into(), ..Default::default() }),
        }
        let an = analysis(&prj, &mut cache, &reports);
        let after = an.report(&prj, k).unwrap();
        assert_ne!(before.rows, after.rows, "{k:?}");
        assert_eq!(an.reports_computed(), 2, "{k:?}");
        same_as_the_function(&prj, &an, &reports, &[k], "its edited example");
    }
}

#[test]
fn the_potential_list_follows_the_wires() {
    let reports = builtin();
    let k = ReportKind::PotentialList;
    let r = reports.iter().find(|r| r.name == k.name()).unwrap();
    let mut prj = openecraft_core::sample::bench_project(30, 1);
    let mut cache = QueryDb::default();
    let before = analysis(&prj, &mut cache, &reports).report(&prj, k).unwrap();
    // A wire taken away changes the netlist.
    for p in prj.pages.iter_mut().filter(|p| !p.wires.is_empty()) {
        p.wires.clear();
    }
    let an = analysis(&prj, &mut cache, &reports);
    let after = an.report(&prj, k).unwrap();
    assert_ne!(before.rows, after.rows);
    assert_eq!(*after, (r.run)(&prj, &an).unwrap());
}

#[test]
fn the_device_list_is_kept_by_an_unrelated_edit_and_computed_again_by_its_own() {
    let reports = builtin();
    let (_, mut prj) = with_strips();
    let mut cache = QueryDb::default();
    let first = analysis(&prj, &mut cache, &reports);
    let before = first.report(&prj, ReportKind::DeviceList).unwrap();
    assert_eq!(first.reports_computed(), 1);

    // The revisions, the report blocks, the layers and the counter of ids are not read; neither is another
    // analysis of the same project.
    prj.revisions.push(Default::default());
    prj.report_blocks.push(Default::default());
    prj.layers.push(Default::default());
    prj.next_id += 10;
    for _ in 0..2 {
        let an = analysis(&prj, &mut cache, &reports);
        assert!(Arc::ptr_eq(&before, &an.report(&prj, ReportKind::DeviceList).unwrap()));
        assert_eq!(an.reports_computed(), 1);
        assert!(an.reports_undeclared().is_empty());
    }

    // The project info is read (a property can show it), so are a page and the devices.
    prj.info.name.push('x');
    let an = analysis(&prj, &mut cache, &reports);
    same_as_the_function(&prj, &an, &reports, &[ReportKind::DeviceList], "the info edited");
    assert_eq!(an.reports_computed(), 2);
    prj.pages[0].description.push('x');
    let an = analysis(&prj, &mut cache, &reports);
    same_as_the_function(&prj, &an, &reports, &[ReportKind::DeviceList], "a page edited");
    assert_eq!(an.reports_computed(), 3);
    let tag = an.index.sorted_tags()[0].clone();
    prj.devices.entry(tag).or_default().description = "Described E3".into();
    let an = analysis(&prj, &mut cache, &reports);
    let after = an.report(&prj, ReportKind::DeviceList).unwrap();
    assert!(after.rows.iter().any(|r| r.iter().any(|c| c == "Described E3")));
    same_as_the_function(&prj, &an, &reports, &[ReportKind::DeviceList], "a device edited");
    assert_eq!(an.reports_computed(), 4);
}

#[test]
fn the_device_list_follows_the_project_info_a_property_of_the_devices_shows() {
    use openecraft_core::model::properties::{FormatDef, Group, ObjectClass, PropDef};
    let reports = builtin();
    let (_, mut prj) = with_strips();
    let plant = PropDef { key: "user.plant".into(), name: "Plant".into(), class: ObjectClass::Device, group: Group::User, format: FormatDef { text: "project.name".into(), ..Default::default() }, ..Default::default() };
    openecraft_core::properties::define(&mut prj, plant).unwrap();
    prj.info.name = "Plant A".into();
    let mut cache = QueryDb::default();
    let an = analysis(&prj, &mut cache, &reports);
    let before = an.report(&prj, ReportKind::DeviceList).unwrap();
    assert!(before.rows.iter().any(|r| r.iter().any(|c| c == "Plant A")), "the property column shows the project name");
    same_as_the_function(&prj, &an, &reports, &[ReportKind::DeviceList], "Plant A");
    prj.info.name = "Plant B".into();
    let an = analysis(&prj, &mut cache, &reports);
    let after = an.report(&prj, ReportKind::DeviceList).unwrap();
    assert!(after.rows.iter().any(|r| r.iter().any(|c| c == "Plant B")));
    same_as_the_function(&prj, &an, &reports, &[ReportKind::DeviceList], "Plant B");
}

/// Compares the derived device properties with the columns of the device list; the number of devices compared.
fn same_as_the_device_list(prj: &Project, name: &str) -> usize {
    use openecraft_core::properties::{get, Object};
    let keys = ["device.main_function", "device.shown_function_text", "device.main_reference", "device.aux_functions"];
    let an = openecraft_analysis::builtin_analysis(prj);
    let t = openecraft_analysis::reports::device_list_in(prj, &an, &openecraft_core::tables::ViewUnits::new());
    let mut compared = 0;
    // The first row of a device holds its own values; the further ones (one per part) leave them empty.
    for row in t.rows.iter().filter(|r| !r[1].is_empty()) {
        let dev = Object::Device(row[0].clone());
        let derived: Vec<String> = keys.iter().map(|k| get(prj, &dev, k)).collect();
        assert_eq!(derived, row[1..5].to_vec(), "{name}: {}", row[0]);
        compared += 1;
    }
    compared
}

#[test]
fn the_derived_device_properties_are_what_the_device_list_shows() {
    let compared: usize = openecraft_core::sample::EXAMPLES.iter().map(|ex| same_as_the_device_list(&(ex.build)(), ex.key)).sum();
    assert!(compared > 50, "{compared}");
}

#[test]
fn the_derived_properties_of_a_device_without_a_main_function_are_those_of_the_device_list() {
    use openecraft_core::geom::p;
    use openecraft_core::model::SymbolInst;
    use openecraft_core::properties::{get, Object};
    let mut prj = Project::default();
    let symbol = |id: u64, sym: &str, tag: &str, x: f32, text: &str| SymbolInst { id, sym: sym.into(), tag: tag.into(), pos: p(x, 100.0), function_text: text.into(), ..Default::default() };
    // The right contact is drawn first: the index sorts the auxiliary functions by place.
    prj.pages[0].symbols = vec![
        symbol(1, "no", "-K1", 200.0, "Right"),
        symbol(2, "no", "-K1", 60.0, "Left"),
        symbol(3, "term", "-X1", 200.0, "Second"),
        symbol(4, "term", "-X1", 60.0, "First"),
        symbol(5, "no", "-X1", 20.0, "Contact"),
    ];
    let (contacts, strip) = (Object::Device("-K1".into()), Object::Device("-X1".into()));
    with_lang(Lang::En, || {
        assert_eq!(same_as_the_device_list(&prj, "English"), 2);
        assert_eq!(get(&prj, &contacts, "device.main_function"), "(missing main function)");
        assert_eq!(get(&prj, &contacts, "device.shown_function_text"), "Left");
        assert_eq!(get(&prj, &contacts, "device.aux_functions"), "2");
        assert!(get(&prj, &strip, "device.main_function").ends_with(" ×2"));
        assert_eq!(get(&prj, &strip, "device.shown_function_text"), "Second");
    });
    with_lang(Lang::De, || {
        assert_eq!(same_as_the_device_list(&prj, "German"), 2);
        assert_eq!(get(&prj, &contacts, "device.main_function"), "(Hauptfunktion fehlt)");
    });
}

/// The analysis with the built-in reports and the definitions of `prj`, the reports made anew for
/// every analysis as the session makes them (so the functions of a definition have new addresses).
fn with_defs(prj: &Project, cache: &mut QueryDb) -> Analysis {
    let mut an = cache.analyse(prj);
    an.set_reports(openecraft_analysis::builtin_reports(prj));
    an
}

/// A definition for every root, the object roots with columns that reach the project information,
/// a part, a set, a property of the user and the cross references.
fn defs() -> Vec<openecraft_core::forms::ReportDef> {
    use openecraft_core::forms::{ReportColumn, ReportDef, ReportRoot};
    let def = |name: &str, root: ReportRoot, formats: &[&str]| ReportDef {
        name: format!("def_{name}"),
        root,
        columns: formats.iter().map(|f| ReportColumn { header: f.to_string().into(), format: f.to_string(), ..Default::default() }).collect(),
        ..Default::default()
    };
    vec![
        def("pages", ReportRoot::Page, &["page.name", "page.description", "project.name"]),
        def("functions", ReportRoot::Function, &["device.tag", "function.cross_references", "part.number", "project.name"]),
        def("devices", ReportRoot::Device, &["device.tag", "count(device_functions)", "part.number", "user.plant", "device.description"]),
        def("cables", ReportRoot::Cable, &["cable.tag", "project.name"]),
        def("parts", ReportRoot::Part, &["part.number", "project.name"]),
        def("nets", ReportRoot::Net, &["name", "type", "connection_points"]),
        def("plc", ReportRoot::PlcChannel, &["card", "address", "symbolic"]),
        def("hoses", ReportRoot::Hose, &["number", "from", "medium"]),
        def("tubing", ReportRoot::Tubing, &["type", "part", "pieces"]),
        def("loops", ReportRoot::PctLoop, &["name", "devices"]),
        def("markers", ReportRoot::Marker, &["text", "count", "group"]),
        def("connections", ReportRoot::Connection, &["key", "from", "to_device", "cross_section", "page", "to_page"]),
        def("terminals", ReportRoot::Terminal, &["strip", "side", "target", "page"]),
        def("plug_pins", ReportRoot::PlugPin, &["plug", "pin", "target", "page"]),
        def("points", ReportRoot::ConnectionPoint, &["device", "point", "function", "target", "page"]),
        def("cores", ReportRoot::CableCore, &["cable", "core", "source", "potential", "reserve"]),
        def("strips", ReportRoot::TerminalStrip, &["strip", "terminals", "connected", "length", "pages"]),
        def("strip_elements", ReportRoot::StripElement, &["strip", "number", "kind", "designation", "jumper", "start"]),
        def("routes", ReportRoot::Route, &["designation", "enclosures", "length", "bundles"]),
        def("bundles", ReportRoot::Bundle, &["name", "items", "contents"]),
        def("field_cables", ReportRoot::FieldCable, &["cable", "route", "length"]),
        def("bonding", ReportRoot::Bonding, &["from", "kind", "if(point, state, part)"]),
    ]
}

/// `prj` with a name, a property of the devices showing it and the definitions of [`defs`].
fn with_definitions(mut prj: Project) -> Project {
    use openecraft_core::model::properties::{FormatDef, Group, ObjectClass, PropDef};
    let plant = PropDef { key: "user.plant".into(), name: "Plant".into(), class: ObjectClass::Device, group: Group::User, format: FormatDef { text: "project.name".into(), ..Default::default() }, ..Default::default() };
    openecraft_core::properties::define(&mut prj, plant).unwrap();
    prj.info.name = "Plant A".into();
    prj.forms.report_defs = defs();
    prj
}

/// The demo, every example and a bench project, each with the definitions.
fn definition_projects() -> Vec<(String, Project)> {
    let mut projects = vec![("demo".to_string(), openecraft_core::sample::demo_project()), ("bench".to_string(), openecraft_core::sample::bench_project(60, 2026))];
    projects.extend(openecraft_core::sample::EXAMPLES.iter().map(|e| (e.key.to_string(), (e.build)())));
    projects.push(("frames".to_string(), with_frames()));
    projects.into_iter().map(|(on, prj)| (on, with_definitions(prj))).collect()
}

#[test]
fn a_definition_declares_its_reads_and_gives_the_table_of_its_run() {
    use openecraft_analysis::report_def::{areas, run};
    let defs = defs();
    for (on, prj) in &definition_projects() {
        for lang in [Lang::En, Lang::De] {
            with_lang(lang, || {
                let an = with_defs(prj, &mut QueryDb::default());
                for d in &defs {
                    let r = an.reports().iter().find(|r| r.name == d.name).unwrap();
                    assert!(r.reads.is_some() && r.key.is_some() && r.areas == areas(d), "{}", d.name);
                    assert_eq!(*an.report(prj, ReportId::new(&d.name)).unwrap(), run(prj, &an, d).unwrap(), "{} on {on} in {lang:?}", d.name);
                }
                assert_eq!(an.reports_computed(), defs.len(), "computed by the queries on {on}");
                assert!(an.reports_undeclared().is_empty(), "{on}: {:?}", an.reports_undeclared());
            });
        }
    }
}

#[test]
fn what_the_formats_of_a_definition_read_is_in_its_areas() {
    use openecraft_analysis::report_def::{areas, root_areas};
    use openecraft_core::block_format::evaluate_text_in;
    use openecraft_core::forms::ReportRoot;
    use openecraft_core::properties::Object;
    let mut seen = std::collections::BTreeSet::new();
    for (on, prj) in &definition_projects() {
        for d in defs().iter().filter(|d| !d.root.analysed()) {
            let objects: Vec<Object> = match &d.root {
                ReportRoot::Page => prj.pages.iter().map(|p| Object::Page(p.id)).collect(),
                ReportRoot::Function => prj.pages.iter().flat_map(|p| &p.symbols).map(|s| Object::Function(s.id)).collect(),
                ReportRoot::Device => prj.all_tags().into_iter().map(Object::Device).collect(),
                ReportRoot::Cable => prj.cables.iter().map(|c| Object::Cable(c.tag.clone())).collect(),
                ReportRoot::Part => prj.parts.iter().map(|p| Object::Part(p.number.clone())).collect(),
                root => unreachable!("{root:?} is analysed"),
            };
            let declared = areas(d);
            for obj in &objects {
                for c in &d.columns {
                    for read in evaluate_text_in(prj, None, obj, &c.format).unwrap().reads {
                        let class = read.object.split_once(':').map_or(read.object.as_str(), |(c, _)| c);
                        let mut wanted: Vec<Area> = match class {
                            "project" => vec![Area::Info],
                            "device" | "function" | "page" | "cable" | "pin" | "part" => vec![Area::Pages, Area::Rest],
                            "net" => root_areas(&ReportRoot::Net).to_vec(),
                            "plc" => root_areas(&ReportRoot::PlcChannel).to_vec(),
                            "hose" => root_areas(&ReportRoot::Hose).to_vec(),
                            "tubing" => root_areas(&ReportRoot::Tubing).to_vec(),
                            "loop" => root_areas(&ReportRoot::PctLoop).to_vec(),
                            "marker" => root_areas(&ReportRoot::Marker).to_vec(),
                            "connection" => root_areas(&ReportRoot::Connection).to_vec(),
                            "terminal" => root_areas(&ReportRoot::Terminal).to_vec(),
                            "plug_pin" => root_areas(&ReportRoot::PlugPin).to_vec(),
                            "connection_point" => root_areas(&ReportRoot::ConnectionPoint).to_vec(),
                            "cable_core" => root_areas(&ReportRoot::CableCore).to_vec(),
                            "terminal_strip" => root_areas(&ReportRoot::TerminalStrip).to_vec(),
                            "strip_element" => root_areas(&ReportRoot::StripElement).to_vec(),
                            "route" => root_areas(&ReportRoot::Route).to_vec(),
                            "bundle" => root_areas(&ReportRoot::Bundle).to_vec(),
                            "field_cable" => root_areas(&ReportRoot::FieldCable).to_vec(),
                            "bonding" => root_areas(&ReportRoot::Bonding).to_vec(),
                            other => panic!("{}: a read of an unknown kind {other:?} ({read:?}) on {on}", d.name),
                        };
                        if read.key.starts_with("project.") {
                            wanted.push(Area::Info);
                        }
                        seen.extend(wanted.iter().copied());
                        assert!(wanted.iter().all(|a| declared.contains(a)), "{}: {read:?} on {on} reads {wanted:?}, declared {declared:?}", d.name);
                    }
                }
            }
        }
    }
    assert!(seen.contains(&Area::Info), "a format reads the project information");
}

/// An edit of a project, with what it edits.
type Edit = (&'static str, fn(&mut Project));

#[test]
fn a_definition_is_kept_by_an_unrelated_edit_and_computed_again_by_its_own() {
    use openecraft_analysis::report_def::run;
    let (_, prj) = with_strips();
    let mut prj = with_definitions(prj);
    let id = ReportId::new("def_devices");
    let def = |prj: &Project| prj.forms.report_defs.iter().find(|d| d.name == "def_devices").unwrap().clone();
    let mut cache = QueryDb::default();
    let first = with_defs(&prj, &mut cache);
    let before = first.report(&prj, id).unwrap();
    assert_eq!(first.reports_computed(), 1);

    let unrelated: [Edit; 6] = [
        ("a revision", |p| p.revisions.push(Default::default())),
        ("a report block", |p| p.report_blocks.push(Default::default())),
        ("a layer", |p| p.layers.push(Default::default())),
        ("the counter of ids", |p| p.next_id += 10),
        ("another definition", |p| p.forms.report_defs.push(openecraft_core::forms::ReportDef { name: "def_more".into(), ..Default::default() })),
        ("a title block", |p| p.forms.title_blocks.push(Default::default())),
    ];
    for (what, edit) in unrelated {
        edit(&mut prj);
        let an = with_defs(&prj, &mut cache);
        assert!(Arc::ptr_eq(&before, &an.report(&prj, id).unwrap()), "kept after {what}");
        assert_eq!(an.reports_computed(), 1, "{what}");
        assert!(an.reports_undeclared().is_empty());
    }

    let own: [Edit; 4] = [
        ("a page", |p| p.pages[0].description.push('x')),
        ("a device", |p| {
            let tag = p.all_tags()[0].clone();
            p.devices.entry(tag).or_default().description = "Described E5".into();
        }),
        ("the project information", |p| p.info.name = "Plant B".into()),
        ("its column", |p| p.forms.report_defs.iter_mut().find(|d| d.name == "def_devices").unwrap().columns[0].format = "tag".into()),
    ];
    for (n, (what, edit)) in own.into_iter().enumerate() {
        edit(&mut prj);
        let an = with_defs(&prj, &mut cache);
        assert_eq!(*an.report(&prj, id).unwrap(), run(&prj, &an, &def(&prj)).unwrap(), "{what}");
        assert_eq!(an.reports_computed(), n + 2, "computed again after {what}");
        assert!(an.reports_undeclared().is_empty());
    }
    let an = with_defs(&prj, &mut cache);
    let after = an.report(&prj, id).unwrap();
    assert!(after.rows.iter().any(|r| r.iter().any(|c| c == "Described E5")));
    assert!(after.rows.iter().any(|r| r.iter().any(|c| c == "Plant B")), "the property of the user shows the new project name");
}

#[test]
fn a_kept_table_is_that_of_a_fresh_run_after_every_kind_of_edit() {
    use openecraft_analysis::report_def::run;
    use openecraft_core::forms::{ReportColumn, ReportDef, ReportRoot};
    use openecraft_core::model::PartRef;
    let mut prj = with_definitions(openecraft_core::sample::demo_project());
    let of_sets = |name: &str, root: ReportRoot, each: &str, formats: &[&str]| ReportDef {
        name: name.into(),
        root,
        each: each.into(),
        columns: formats.iter().map(|f| ReportColumn { header: f.to_string().into(), format: f.to_string(), ..Default::default() }).collect(),
        ..Default::default()
    };
    prj.forms.report_defs.extend([
        of_sets("def_places", ReportRoot::Device, "", &["device.tag", "device.main_function", "device.main_reference", "device.manufacturers"]),
        of_sets("def_part_rows", ReportRoot::Device, "device_parts", &["device.tag", "part.number", "quantity", "part.manufacturer"]),
        of_sets("def_pins", ReportRoot::Function, "connection_points", &["device.tag", "kind"]),
    ]);
    let tag = prj.all_tags()[0].clone();
    prj.devices.entry(tag).or_default().parts.push(PartRef { number: "NEW.1".into(), count: 2, ..Default::default() });
    let edits: [Edit; 13] = [
        ("a part that was missing", |p| p.parts.push(openecraft_core::parts::Part { number: "NEW.1".into(), manufacturer: "Maker E5".into(), ..Default::default() })),
        ("the order of the symbols", |p| p.pages.iter_mut().for_each(|pg| pg.symbols.reverse())),
        ("a page name", |p| p.pages[0].name = "E5".into()),
        ("the order of the pages", |p| p.pages.swap(0, 1)),
        ("the format of the cross references", |p| p.xref.prefix = "//".into()),
        ("a plot frame", |p| {
            p.forms.frames.push(openecraft_core::frame::PlotFrame { name: "Wide".into(), columns: 20, ..Default::default() });
            p.forms.default_frame = "Wide".into();
        }),
        ("the format of a property of the user", |p| {
            p.info.creator = "Creator E5".into();
            p.property_db.properties.iter_mut().find(|d| d.key == "user.plant").unwrap().format.text = "project.creator".into();
        }),
        ("the text of the wire markers", |p| p.marking.wire_text = openecraft_core::marking::WireText::Destination),
        ("a marker material", |p| p.marking.device_material = "E5.MARK".into()),
        ("a planned loop", |p| p.pct_loops.push(openecraft_core::process::PctLoop { name: "E5".into(), ..Default::default() })),
        ("a device description", |p| p.devices.values_mut().for_each(|d| d.description.push('x'))),
        ("the wires", |p| p.pages.iter_mut().for_each(|pg| pg.wires.clear())),
        ("a page less", |p| p.pages.truncate(1)),
    ];
    let mut cache = QueryDb::default();
    let names: Vec<ReportId> = prj.forms.report_defs.iter().map(|d| ReportId::new(&d.name)).collect();
    let tables = |prj: &Project, cache: &mut QueryDb, what: &str| -> Vec<_> {
        let an = with_defs(prj, cache);
        let made: Vec<_> = names.iter().zip(&prj.forms.report_defs).map(|(id, def)| {
            let kept = an.report(prj, *id).unwrap();
            assert_eq!(*kept, run(prj, &an, def).unwrap(), "{} after {what}", def.name);
            kept
        }).collect();
        assert!(an.reports_undeclared().is_empty(), "{what}: {:?}", an.reports_undeclared());
        made
    };
    let mut before = tables(&prj, &mut cache, "nothing");
    let mut changed = 0;
    for (what, edit) in edits {
        edit(&mut prj);
        let after = tables(&prj, &mut cache, what);
        changed += usize::from(before.iter().zip(&after).any(|(a, b)| a != b));
        before = after;
    }
    assert!(changed > 6, "the edits change tables: {changed}");
}

#[test]
fn a_definition_and_the_device_list_follow_the_settings_of_this_computer_a_format_shows() {
    use openecraft_core::forms::{ReportColumn, ReportDef};
    use openecraft_core::settings::{with_levels, Levels, UNDO_STEPS};
    let mut prj = with_definitions(openecraft_core::sample::demo_project());
    prj.property_db.properties.iter_mut().find(|d| d.key == "user.plant").unwrap().format.text = "project.undo_steps".into();
    prj.forms.report_defs = vec![ReportDef { name: "def_steps".into(), columns: vec![ReportColumn { header: "Steps".into(), format: "project.undo_steps".into(), ..Default::default() }], ..Default::default() }];
    let an = with_defs(&prj, &mut QueryDb::default());
    let with = |steps: &str, id: ReportId| with_levels(Levels { user: [(UNDO_STEPS.to_string(), steps.to_string())].into(), ..Default::default() }, || an.report(&prj, id).unwrap());
    for id in [ReportId::new("def_steps"), ReportId::from(ReportKind::DeviceList)] {
        let (first, again, other) = (with("4321", id), with("4321", id), with("4322", id));
        assert!(Arc::ptr_eq(&first, &again), "kept while the settings stay");
        let shows = |t: &openecraft_core::table::Table, text: &str| t.rows.iter().any(|r| r.iter().any(|c| c == text));
        assert!(shows(&first, "4321") && shows(&other, "4322") && !shows(&other, "4321"), "{id:?}");
    }
}

#[test]
fn the_connection_list_shows_the_columns_numbered_over_the_project_as_its_function() {
    let reports = builtin();
    let k = ReportKind::ConnectionList;
    let mut prj = with_frames();
    // A schematic page before the others, whose columns those count on over the project.
    let id = prj.new_id();
    prj.pages.insert(0, openecraft_core::model::Page::new(id, "0", "", openecraft_core::model::PageKind::Schematic));
    let each = analysis(&prj, &mut QueryDb::default(), &reports).report(&prj, k).unwrap();
    prj.forms.frames.last_mut().unwrap().column_numbering = openecraft_core::frame::ColumnNumbering::Project;
    let an = analysis(&prj, &mut QueryDb::default(), &reports);
    same_as_the_function(&prj, &an, &reports, &[k], "columns over the project");
    assert_ne!(each.rows, an.report(&prj, k).unwrap().rows);
}

#[test]
fn a_connection_definition_follows_the_connections() {
    use openecraft_analysis::report_def::run;
    let mut prj = openecraft_core::sample::bench_project(30, 1);
    prj.forms.report_defs = defs();
    let def = prj.forms.report_defs.iter().find(|d| d.name == "def_connections").unwrap().clone();
    let id = ReportId::new("def_connections");
    let mut cache = QueryDb::default();
    let before = with_defs(&prj, &mut cache).report(&prj, id).unwrap();
    assert!(!before.rows.is_empty());
    prj.revisions.push(Default::default());
    let an = with_defs(&prj, &mut cache);
    assert!(Arc::ptr_eq(&before, &an.report(&prj, id).unwrap()));
    assert_eq!(an.reports_computed(), 1);
    for p in prj.pages.iter_mut() {
        p.wires.clear();
    }
    let an = with_defs(&prj, &mut cache);
    let after = an.report(&prj, id).unwrap();
    assert_eq!(an.reports_computed(), 2);
    assert!(after.rows.len() < before.rows.len());
    assert_eq!(*after, run(&prj, &an, &def).unwrap());
    assert!(an.reports_undeclared().is_empty());
}

#[test]
fn a_net_definition_follows_the_netlist() {
    use openecraft_analysis::report_def::run;
    let mut prj = openecraft_core::sample::bench_project(30, 1);
    prj.forms.report_defs = defs();
    let id = ReportId::new("def_nets");
    let mut cache = QueryDb::default();
    let before = with_defs(&prj, &mut cache).report(&prj, id).unwrap();
    prj.revisions.push(Default::default());
    let an = with_defs(&prj, &mut cache);
    assert!(Arc::ptr_eq(&before, &an.report(&prj, id).unwrap()));
    assert_eq!(an.reports_computed(), 1);
    for p in prj.pages.iter_mut().filter(|p| !p.wires.is_empty()) {
        p.wires.clear();
    }
    let an = with_defs(&prj, &mut cache);
    let after = an.report(&prj, id).unwrap();
    assert_eq!(an.reports_computed(), 2);
    assert_ne!(before.rows, after.rows);
    assert_eq!(*after, run(&prj, &an, &prj.forms.report_defs[5]).unwrap());
    assert!(an.reports_undeclared().is_empty());
}

/// The reports of 3.20 PR 6 that keep their functions (`report_def::shipped` says why) and declare their reads.
const KEPT: [ReportKind; 5] = [ReportKind::TableOfContents, ReportKind::CableTotals, ReportKind::FluidDeviceGroups, ReportKind::HoseConfiguration, ReportKind::PanelLegend];

#[test]
fn the_reports_kept_as_functions_declare_their_reads_and_give_their_tables() {
    let reports = builtin();
    let mut projects = vec![("demo".to_string(), openecraft_core::sample::demo_project()), ("bench".to_string(), openecraft_core::sample::bench_project(30, 1))];
    projects.extend(openecraft_core::sample::EXAMPLES.iter().map(|e| (e.key.to_string(), (e.build)())));
    projects.push(("frames".to_string(), with_frames()));
    let mut with_rows = Vec::new();
    for (on, prj) in &projects {
        let an = analysis(prj, &mut QueryDb::default(), &reports);
        for k in KEPT {
            let r = reports.iter().find(|r| r.name == k.name()).unwrap();
            assert!(r.reads.is_some() && !r.areas.is_empty(), "{k:?} declares its reads");
            if !an.report(prj, k).unwrap().rows.is_empty() {
                with_rows.push(k);
            }
        }
        same_as_the_function(prj, &an, &reports, &KEPT, on);
    }
    for k in KEPT {
        assert!(with_rows.contains(&k), "{k:?} has rows in one of the projects");
    }
}

#[test]
fn the_reports_kept_as_functions_are_kept_by_what_they_do_not_read_and_follow_what_they_read() {
    let reports = builtin();
    for k in KEPT {
        let mut prj = example_with_rows(k);
        let mut cache = QueryDb::default();
        let first = analysis(&prj, &mut cache, &reports);
        let before = first.report(&prj, k).unwrap();
        assert_eq!(first.reports_computed(), 1, "{k:?}");

        // The info, the revisions, the report blocks and the counter of ids are not read.
        prj.info.name.push('x');
        prj.revisions.push(Default::default());
        prj.report_blocks.push(Default::default());
        prj.next_id += 10;
        let an = analysis(&prj, &mut cache, &reports);
        assert!(Arc::ptr_eq(&before, &an.report(&prj, k).unwrap()), "{k:?}");
        assert_eq!(an.reports_computed(), 1, "{k:?}");

        // What each shows outside the pages is read: the table changes.
        match k {
            ReportKind::TableOfContents => prj.pages[0].description.push('x'),
            ReportKind::CableTotals => prj.cables.iter_mut().for_each(|c| c.length += 1.5),
            ReportKind::FluidDeviceGroups => prj.fluid.groups[0].description.push('x'),
            ReportKind::HoseConfiguration => prj.fluid.size = "8 mm".into(),
            _ => prj.layout.enclosures.iter_mut().for_each(|e| e.name.push('x')),
        }
        let an = analysis(&prj, &mut cache, &reports);
        let after = an.report(&prj, k).unwrap();
        assert_eq!(an.reports_computed(), 2, "{k:?}");
        assert_ne!(before.rows, after.rows, "{k:?}");
        same_as_the_function(&prj, &an, &reports, &[k], "its edited example");
    }
}
