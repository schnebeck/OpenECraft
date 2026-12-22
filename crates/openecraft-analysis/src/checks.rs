//! The built-in project checks ("Prüfläufe"): finds typical engineering mistakes.
//! Every check is a registry entry ([`Check`]) with a snake_case name and a title, so
//! the front ends list and run them like the checks of plugins; [`builtin`] gives the
//! list, [`run_builtin`] the issues of all of them.

use openecraft_i18n::{tr, tr_const, tr_fmt};
use openecraft_core::ext::Check;
use openecraft_core::index::Index;
use openecraft_core::model::*;
use openecraft_core::model::frame::PlotFrame;
use openecraft_core::netlist::{pin_designation, Netlist, PinRef};
use openecraft_core::panel::{self, RoutedWire};
use crate::reports::{fill_spot, loc_str};
use openecraft_core::analysis::Analysis;
use openecraft_core::report_queries::{Area, Reader};
use openecraft_core::issue::{Issue, Severity};
use openecraft_core::symbols::Func;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

fn entry(name: &'static str, title: &'static str, run: impl Fn(&Project, &Analysis) -> Vec<Issue> + Send + Sync + 'static) -> Check {
    Check { name: name.into(), title: title.into(), run: Arc::new(move |prj, an| Ok(run(prj, an))), scope: Default::default(), reads: Default::default(), pages: None, explanation: None, trade: String::new() }
}

/// A check that reads the `areas` of its reader and nothing else: `run` gets the project with only the project
/// areas among them ([`Reader::view`]) and the reader for the rest.
fn reading(name: &'static str, title: &'static str, areas: &'static [Area], run: impl Fn(&Project, &Reader) -> Vec<Issue> + Send + Sync + 'static) -> Check {
    Check::reading(name, title, areas, move |rd| Ok(run(&rd.view(areas), rd)))
}

/// The trade of a built-in check ([`Check::trade`]): empty for those of the project as a whole (pages, names, parts,
/// languages, settings), else the trade of what it checks.
pub fn trade_of(check: &str) -> &'static str {
    match check {
        "assembly_cycle" | "variant_cycle" | "part_number_case" | "accessories" | "required_accessories" | "integration" | "foreign_keys" | "structure" | "irregular_tags"
        | "representation_types" | "page_numbers" | "letter_codes" | "translations" | "readability" | "moved_lines" | "expensive_formats" | "standards"
        | "property_arrangements" | "preplanning" | "plot_frame_areas" | "values_at_disallowed_levels" | "item_numbers" => "",
        "mounting_pages" | "duct_fill" | "climate" | "temperature_rise" | "enclosure_models" | "separation" | "mounting_marks" | "routing_3d" => "mechanical",
        "fluid_and_process" => "fluid",
        "buildings" | "installation" => "installation",
        _ => "electrical",
    }
}

/// The built-in checks in the order their issues are listed.
pub fn builtin() -> Vec<Check> {
    let checks = vec![
        reading("devices", tr_const!("Devices and connection points"), &[Area::Pages, Area::Rest, Area::Forms, Area::Template, Area::Index, Area::Netlist], |prj, rd| check(prj, rd.index(), rd.netlist())),
        reading("jumpered_open_points", tr_const!("Open connection points of terminals on a jumper"), &[Area::Pages, Area::Rest, Area::Netlist], |prj, rd| open_points(prj, rd.netlist(), true)),
        reading("accessories", tr_const!("Part accessories"), &[Area::Pages, Area::Rest, Area::Template, Area::Index], |prj, rd| check_accessories(prj, rd.index())),
        reading("required_accessories", tr_const!("Required accessories"), &[Area::Pages, Area::Rest, Area::Index], |prj, rd| check_required_accessories(prj, rd.index())),
        Check::declared("assembly_cycle", tr_const!("Assemblies that contain themselves"), |prj| prj.parts.iter().map(|p| (p.number.clone(), assembly_components(prj, p))).collect::<Vec<_>>(), |parts| check_assembly_cycles(parts)),
        Check::declared("variant_cycle", tr_const!("Part variants that are their own base"), |prj| prj.parts.iter().map(|p| (p.number.clone(), if p.inherits() { p.variant_of.clone() } else { String::new() })).collect::<Vec<_>>(), |parts| check_variant_cycles(parts)),
        Check::declared("part_number_case", tr_const!("Part numbers that differ only in case"), |prj| prj.parts.iter().map(|p| p.number.clone()).collect::<Vec<_>>(), |numbers| check_part_number_case(numbers)).explained(tr_const!("Two part numbers differ only in upper and lower case. Most parts databases and ERP systems take them for one part, the project for two. Fix: write the part number the same way everywhere.")),
        entry("mounting_pages", tr_const!("Mounting layout pages"), |prj, _| check_layout(prj)),
        reading("busbars", tr_const!("Busbar systems"), &[Area::Pages, Area::Rest, Area::Netlist], |prj, rd| openecraft_core::panel::busbars::problems(prj, rd.netlist())),
        reading("wires", tr_const!("Cables and wire numbers"), &[Area::Pages, Area::Rest, Area::Netlist, Area::Open], |prj, rd| check_wires(prj, rd.netlist(), rd.open())),
        reading("potentials", tr_const!("Potential definitions"), &[Area::Pages, Area::Rest, Area::Netlist, Area::Open], |prj, rd| check_potentials(prj, rd.netlist(), rd.open())),
        reading("plugs", tr_const!("Plugs"), &[Area::Pages, Area::Rest], |prj, _| openecraft_core::plugs::problems(prj).into_iter().map(|(message, target)| Issue::plain(Severity::Warning, message, target)).collect()),
        reading("connectors", tr_const!("Connector pin-outs and flat cables"), &[Area::Pages, Area::Rest], |prj, _| openecraft_core::pinout::problems(prj)),
        reading("terminal_strips_and_plc", tr_const!("Terminal strips and PLC addresses"), &[Area::Pages, Area::Rest, Area::Netlist], |prj, rd| check_strips_and_plc(prj, rd.netlist())),
        reading("plc_hardware", tr_const!("PLC hardware"), &[Area::Pages, Area::Rest], |prj, _| openecraft_core::plc_hw::problems(prj)),
        entry("duct_fill", tr_const!("Duct fill levels"), |prj, an| check_duct_fill(prj, &an.duct_fill)),
        entry("climate", tr_const!("Enclosure climate"), |prj, _| check_climate(prj)).local(),
        reading("temperature_rise", tr_const!("Temperature-rise verification (IEC 61439-1)"), &[Area::Pages, Area::Rest], |prj, _| openecraft_core::climate::rise::problems(prj)),
        Check::declared("enclosure_models", tr_const!("Maker's enclosure models"), |prj| (prj.layout.enclosures.clone(), prj.parts.clone(), prj.pages.iter().map(|pg| pg.kind).collect::<Vec<_>>()), |(enclosures, parts, kinds)| check_enclosure_models(&Project { layout: openecraft_core::model::Layout { enclosures: enclosures.clone(), ..Default::default() }, parts: parts.clone(), pages: kinds.iter().map(|k| openecraft_core::model::Page::new(0, "1", "", *k)).collect(), ..Project::default() })).local(),
        reading("conflicting_definition_points", tr_const!("Definition points that contradict each other"), &[Area::Pages, Area::Rest, Area::Open, Area::Connections], |prj, rd| {
            let mut v = openecraft_core::conndef::conflicts(prj, rd.open());
            v.extend(openecraft_core::conndef::drawn_plans(prj, rd.connections()));
            v
        }),
        reading("cable_cores", tr_const!("Cable cores and shields"), &[Area::Rest, Area::Connections], |prj, rd| check_cable_cores(prj, rd.connections())),
        reading("orphan_definition_point", tr_const!("Definition points on no line"), &[Area::Pages, Area::Rest], |prj, _| openecraft_core::conndef::orphans(prj)).explained(tr_const!("A connection definition point gives a wire its data (cross-section, colour, number) only where it sits on the wire. This one sits on no wire, so its data is not used. Fix: move it onto its wire, or delete it.")),
        entry("connection_symbols", tr_const!("Connection symbols"), |prj, an| openecraft_core::netlist::junctions::problems(prj, &an.open)),
        entry("cable_definitions", tr_const!("Cable definitions"), |prj, _| openecraft_core::cabledef::problems(prj)),
        entry("cable_sizing", tr_const!("Cable sizing"), |prj, an| openecraft_core::sizing::problems(prj, &an.netlist, &an.open, &an.connections)),
        entry("short_circuit", tr_const!("Short circuit and disconnection"), |prj, an| openecraft_core::shortcircuit::problems(prj, &an.netlist, &an.connections)),
        reading("separation", tr_const!("Internal separation"), &[Area::Pages, Area::Rest, Area::Netlist], |prj, rd| openecraft_core::panel::separation::problems(prj, rd.netlist())),
        entry("assembly_ratings", tr_const!("Assembly ratings (IEC 61439)"), |prj, an| openecraft_core::assembly::problems(prj, &an.netlist, &an.connections)),
        entry("busbar_ratings", tr_const!("Busbar ratings"), |prj, an| {
            openecraft_core::shortcircuit::busbar_problems(prj, &an.netlist, &an.connections, &openecraft_core::shortcircuit::busbar_systems(prj, &an.netlist))
        }),
        reading("loads", tr_const!("Loads and power supplies"), &[Area::Pages, Area::Rest, Area::Netlist], |prj, rd| openecraft_core::loads::problems(prj, rd.netlist())),
        entry("emc", tr_const!("EMC"), |prj, an| openecraft_core::emc::problems(prj, &an.netlist, &an.connections)),
        entry("safety", tr_const!("Safety functions"), |prj, _| openecraft_core::safety::problems(prj)),
        entry("rule_sets", tr_const!("Rule set verification"), |prj, an| openecraft_core::rules::problems(prj, &an.netlist, &an.connections)),
        reading("fluid_and_process", tr_const!("Fluid power and process"), &[Area::Pages, Area::Rest, Area::Index, Area::Open], |prj, rd| check_fluid_and_process(prj, rd.index(), rd.open())),
        reading("single_line", tr_const!("Single-line / multi-line"), &[Area::Pages, Area::Rest, Area::Index, Area::Netlist], |prj, rd| {
            openecraft_core::singleline::problems(prj, rd.index(), rd.netlist()).into_iter().map(|(severity, message, target)| Issue::plain(severity, message, target)).collect()
        }),
        entry("wiring_marks", tr_const!("Wiring marks"), |prj, an| check_wiring_marks(prj, &an.wiring)),
        reading("twin_ferrules", tr_const!("Twin ferrules"), &[Area::Layout, Area::Ends], |prj, rd| check_twin_ferrules(prj, rd.ends())),
        entry("ferrule_sizes", tr_const!("Ferrule sizes"), |prj, an| check_ferrule_sizes(prj, &an.ends, &an.wiring)),
        entry("clamp_wires", tr_const!("Wires at connection points"), |prj, an| check_clamp_wires(prj, &an.connections)),
        entry("terminal_clamps", tr_const!("Wires at terminal clamps"), |prj, an| check_terminal_clamps(prj, &an.connections, &an.ends)),
        Check::declared("mounting_marks", tr_const!("Mounting marks"), |prj| (prj.layout.enclosures.clone(), prj.mounting_marks.clone()), |(enclosures, marks)| check_mounting_marks(&Project { layout: openecraft_core::model::Layout { enclosures: enclosures.clone(), ..Default::default() }, mounting_marks: marks.clone(), ..Project::default() })),
        entry("preplanning", tr_const!("Pre-planning"), |prj, an| openecraft_core::preplanning::issues(prj, &an.index, openecraft_core::settings::max_planning_level(prj))),
        Check::declared("integration", tr_const!("Enterprise integration"), |prj| (prj.integration.clone(), prj.devices.iter().map(|(t, d)| (t.clone(), d.parts.iter().map(|r| r.number.clone()).collect::<Vec<_>>())).collect::<Vec<_>>()), |(integration, devices)| openecraft_integration::integration::problems(&Project { integration: integration.clone(), devices: devices.iter().map(|(t, nums)| (t.clone(), openecraft_core::model::DeviceData { parts: nums.iter().map(|n| openecraft_core::model::PartRef { number: n.clone(), count: 1, total: false, ..Default::default() }).collect(), ..Default::default() })).collect(), ..Project::default() })),
        Check::declared("foreign_keys", tr_const!("Foreign keys"), foreign_keys_without_object, |keys| check_foreign_keys(keys)),
        entry("field_wiring", tr_const!("Field wiring"), |_, an| an.field.issues.clone()),
        entry("buildings", tr_const!("Buildings, levels and shafts"), |prj, _| openecraft_core::panel::buildings::problems(prj)),
        entry("installation", tr_const!("Installation circuits"), |prj, an| openecraft_core::installation::problems(prj, &an.netlist, &an.connections, Some(&|k: &str| an.routing.routed_length(k)))),
        entry("grid_operator", tr_const!("Grid operator rules"), |prj, _| openecraft_core::grid::problems(prj)),
        entry("routing_3d", tr_const!("3D routing"), |_, an| check_routing(&an.routing)),
        reading("structure", tr_const!("Structure identifiers"), &[Area::Pages, Area::Rest], |prj, _| {
            let mut v: Vec<Issue> = openecraft_core::structure::problems(prj).into_iter().map(|message| Issue::plain(Severity::Warning, message, None)).collect();
            v.extend(openecraft_core::structure_boxes::problems(prj));
            v
        }),
        Check::declared(
            "irregular_tags",
            tr_const!("Irregular tags of devices, cables and harnesses"),
            |prj| (prj.names.clone(), prj.cables.iter().map(|c| (c.id, c.tag.clone())).collect::<Vec<_>>(), prj.harnesses.iter().map(|h| (h.id, h.tag.clone())).collect::<Vec<_>>(), prj.structures.segments.clone()),
            |(ids, cables, harnesses, segments)| {
                let cables = cables.iter().map(|(id, tag)| openecraft_core::model::Cable { id: *id, tag: tag.clone(), ..Default::default() }).collect();
                let harnesses = harnesses.iter().map(|(id, tag)| openecraft_core::model::harness::Harness { id: *id, tag: tag.clone(), ..Default::default() }).collect();
                openecraft_core::names::problems(&Project { names: ids.clone(), cables, harnesses, structures: openecraft_core::model::structure::Structures { segments: segments.clone(), ..Default::default() }, ..Project::default() })
            },
        ),
        Check::declared("representation_types", tr_const!("Representation types"), of_inactive_types, |found| check_representation_types(found)).explained(tr_const!("A device is drawn with a symbol of a representation type that is not active in this project. Fix: activate the representation type in the project settings, or replace the symbol by one of an active type.")),
        reading("page_numbers", tr_const!("Page numbers used more than once"), &[Area::Pages, Area::Rest], |prj, _| check_page_numbers(prj)).explained(tr_const!("Two pages have the same name, so a cross reference or an interruption point that names a page cannot tell them apart. Fix: rename or renumber one of the pages.")),
        Check::declared("plot_frame_areas", tr_const!("Path areas of the plot frames"), frames_with_areas, |frames| check_plot_frame_areas(frames)).explained(tr_const!("The path areas of a plot frame say where its columns and rows are. An area that overlaps another gives a position two designations, one outside the border lies where no path is, and one without width or height holds no position. Fix: correct the edges and sizes of the areas in the plot frame tab, or set the frame back to even columns and rows.")),
        reading("interruption_directions", tr_const!("Directions of interruption points"), &[Area::Pages, Area::Rest, Area::Index], |prj, rd| check_interruption_directions(prj, rd.index())).explained(tr_const!("An interruption point continues a connection on another page by its name. A point set to outgoing needs a point of the same name set to incoming on a later page, and the other way round. Fix: correct the name or the direction of the point, or add the missing point on the other page.")),
        reading("letter_codes", tr_const!("Letter codes of the device tags"), &[Area::Pages, Area::Rest], |prj, _| openecraft_core::letter_codes::problems(prj)),
        Check::declared("translations", tr_const!("Project languages"), untranslated, |counts| check_translations(counts)),
        entry("harnesses", tr_const!("Harnesses"), check_harnesses),
        reading("open_wire_ends", tr_const!("Open wire ends"), &[Area::Pages, Area::Rest], |prj, _| check_open_wire_ends(prj)).explained(tr_const!("A wire ends inside the drawing area without reaching a connection point, another wire or an interruption point, so that end connects nothing. Ends near the left and right border are not reported. Fix: extend the wire to the connection point it is meant for, or delete the loose end.")),
        reading("readability", tr_const!("Readability of the pages"), &[Area::Pages, Area::Parts, Area::Rest, Area::Forms, Area::Template, Area::Info, Area::Printing, Area::Index, Area::Netlist, Area::Open], |prj, rd| {
            check_readability(prj, rd.index(), rd.netlist(), rd.open())
        })
        .on_pages(|prj, an, pages| {
            let limits = readability_limits(prj);
            Ok(pages.iter().flat_map(|p| readability_on(prj, &an.index, &an.netlist, &an.open, *p, limits)).collect())
        })
        .comparing(readability_limits),
        entry("moved_lines", tr_const!("Lines left by a move"), |prj, _| check_moved_lines(prj)),
        Check::declared("expensive_formats", tr_const!("Expensive formats"), |prj| prj.property_db.clone(), check_expensive_formats),
        Check::declared("standards", tr_const!("Items from standards further down the list"), |prj| (prj.standards.clone(), used_library_keys(prj)), |(standards, used)| check_standards(&Project { standards: standards.clone(), ..Project::default() }, used)),
        Check::declared("item_numbers", tr_const!("Item numbers of the project's symbols and function definitions"), openecraft_core::item_numbers::stored, |found| openecraft_core::item_numbers::problems(found)).explained(tr_const!("A symbol or function definition of the project keeps an item number that does not fit the numbering scheme of its kind, that another item of its kind has, or whose connection points segment differs from its connection points. Fix: give it another number with set_item_number, or correct its connection points.")),
        Check::declared("values_at_disallowed_levels", tr_const!("Property values at levels no longer allowed"), openecraft_core::properties::disallowed_values, |found| check_disallowed_values(found)).explained(tr_const!("The definition of a property was narrowed to fewer levels, but values set before stay at a level it no longer allows. They no longer apply and cannot be changed; they apply again when the level is allowed again. Fix: remove them, or allow the level in the property definition again.")),
        Check::declared("property_arrangements", tr_const!("Property arrangements"), |prj| (prj.property_db.clone(), prj.scheme_usage(), prj.library_ids.get(openecraft_core::props::KIND).cloned().unwrap_or_default()), |(db, used, ids)| db.unused_schemes(used, &|name| ids.get(name).cloned().unwrap_or_else(|| Project::derived_library_id(openecraft_core::props::KIND, name))).into_iter().map(|s| openecraft_core::issue!(Severity::Info, None, "Property arrangement {} is not used", s.name)).collect()).explained(tr_const!("No object of the project uses this property arrangement. Fix: assign it where it is needed, or delete it from the project.")),
    ];
    checks.into_iter().map(|c| { let trade = trade_of(&c.name); c.of_trade(trade) }).collect()
}

/// Symbols of devices drawn in a representation type the project does not use
/// ([`openecraft_core::representation::ACTIVE_TYPES`], which may come from the settings of this computer): page, id, tag and type.
fn of_inactive_types(prj: &Project) -> Vec<(usize, u64, String, &'static str)> {
    use openecraft_core::representation::{is_active, symbol_type, TYPES};
    let inactive: Vec<&str> = TYPES.iter().filter(|ty| ty.has_function && !is_active(prj, ty)).map(|ty| ty.key).collect();
    if inactive.is_empty() {
        return Vec::new();
    }
    let mut v = Vec::new();
    for (pi, s) in prj.pages.iter().enumerate().flat_map(|(pi, pg)| pg.symbols.iter().map(move |s| (pi, s))).filter(|(_, s)| !s.tag.is_empty() && !s.is_cable_symbol()) {
        let ty = symbol_type(prj, pi, &s.sym);
        if inactive.contains(&ty.key) && prj.symbol(&s.sym).is_some_and(|d| d.func.has_tag()) {
            v.push((pi, s.id, s.tag.clone(), ty.key));
        }
    }
    v
}

fn check_representation_types(found: &[(usize, u64, String, &'static str)]) -> Vec<Issue> {
    found.iter().map(|(page, id, tag, ty)| openecraft_core::issue!(Severity::Warning, Some((*page, *id)), "{}: the representation type {} is not active in this project", tag, ty).discriminated(*ty)).collect()
}

/// The plot frames of the project with path areas of their own, each with the first page that uses it.
fn frames_with_areas(prj: &Project) -> Vec<(PlotFrame, Option<usize>)> {
    let frames = prj.resolved_items("plot_frame", |s| s.plot_frame, |f| &f.name);
    let used = |name: &str| (0..prj.pages.len()).find(|&pi| openecraft_core::frame::page_frame_name(prj, pi) == name);
    frames.into_iter().filter(|f| !f.column_areas.is_empty() || !f.row_areas.is_empty()).map(|f| (f.clone(), used(&f.name))).collect()
}

/// Path areas of plot frames that overlap one another, lie outside the border or have no size.
fn check_plot_frame_areas(frames: &[(PlotFrame, Option<usize>)]) -> Vec<Issue> {
    const EPS: f32 = 0.01;
    let mut v = Vec::new();
    for (f, page) in frames {
        let (name, target, b) = (openecraft_core::frame::display_name(&f.name), page.map(|pi| (pi, 0)), f.border());
        for (columns, areas, (lo, hi)) in [(true, &f.column_areas, (b.min.x, b.max.x)), (false, &f.row_areas, (b.min.y, b.max.y))] {
            let label = |i: usize| if columns { f.column_labels.label(i) } else { f.row_labels.label(i) };
            for (i, &[at, size]) in areas.iter().enumerate() {
                if size.is_nan() || size <= 0.0 {
                    v.push(if columns { openecraft_core::issue!(Severity::Warning, target, "Plot frame {}: column {} has no width", name, label(i)) } else { openecraft_core::issue!(Severity::Warning, target, "Plot frame {}: row {} has no height", name, label(i)) });
                    continue;
                }
                if at < lo - EPS || at + size > hi + EPS {
                    v.push(if columns { openecraft_core::issue!(Severity::Warning, target, "Plot frame {}: column {} lies outside the border", name, label(i)) } else { openecraft_core::issue!(Severity::Warning, target, "Plot frame {}: row {} lies outside the border", name, label(i)) });
                }
                for (j, &[at2, size2]) in areas.iter().enumerate().skip(i + 1) {
                    if size2 > 0.0 && at < at2 + size2 - EPS && at2 < at + size - EPS {
                        v.push(if columns { openecraft_core::issue!(Severity::Warning, target, "Plot frame {}: columns {} and {} overlap", name, label(i), label(j)) } else { openecraft_core::issue!(Severity::Warning, target, "Plot frame {}: rows {} and {} overlap", name, label(i), label(j)) });
                    }
                }
            }
        }
    }
    v
}

/// Pages whose full name (designation and number, `structure::page_full_name`) a page before them has: cross
/// references and the pages a name finds cannot tell them apart. Pages of different designations may share a number.
fn check_page_numbers(prj: &Project) -> Vec<Issue> {
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut v = Vec::new();
    for (pi, pg) in prj.pages.iter().enumerate() {
        let full = openecraft_core::structure::page_full_name(pg);
        if !seen.insert(full.clone()) {
            v.push(openecraft_core::issue!(Severity::Warning, Some((pi, 0)), "Page name {} is used more than once: cross references are ambiguous", full).about([pg.id]).discriminated(""));
        }
    }
    v
}

/// Interruption points that run from page to page ([`InterruptionMode::Chain`]) against their direction: one set to
/// incoming on the first page of its name or to outgoing on the last, and one whose next (or previous) page of the
/// name has no point that comes in (goes out) there, so that it refers to points of its own direction
/// ([`openecraft_core::index::chain_targets`]).
fn check_interruption_directions(prj: &Project, idx: &Index) -> Vec<Issue> {
    use openecraft_core::index::chain_targets;
    if prj.xref.interruptions != InterruptionMode::Chain {
        return Vec::new();
    }
    let mut v = Vec::new();
    for locs in idx.interruptions.values() {
        let mut all = locs.clone();
        all.sort_by_key(|l| l.order(prj));
        let (first, last) = (all[0].page, all[all.len() - 1].page);
        if first == last {
            continue;
        }
        for (at, l) in all.iter().enumerate() {
            let Some(s) = prj.pages[l.page].symbols.iter().find(|s| s.id == l.sym_id) else { continue };
            let target = Some((l.page, l.sym_id));
            let set = openecraft_core::references::chain_direction(prj, s);
            if l.page == first && set == Some(false) {
                v.push(openecraft_core::issue!(Severity::Warning, target, "Interruption point '{}' is set to incoming, but no earlier page has a point of its name", s.label).discriminated(""));
                continue;
            }
            if l.page == last && set == Some(true) {
                v.push(openecraft_core::issue!(Severity::Warning, target, "Interruption point '{}' is set to outgoing, but no later page has a point of its name", s.label).discriminated(""));
                continue;
            }
            let (there, other_way) = chain_targets(prj, &all, at);
            if let Some(t) = there.first().filter(|_| !other_way) {
                let page = &prj.pages[t.page].name;
                let found = if t.page > l.page {
                    openecraft_core::issue!(Severity::Warning, target, "Interruption point '{}' goes on at page {}, where no point of its name comes in", s.label, page)
                } else {
                    openecraft_core::issue!(Severity::Warning, target, "Interruption point '{}' comes from page {}, where no point of its name goes out", s.label, page)
                };
                v.push(found.about([prj.pages[t.page].id]).discriminated(""));
            }
        }
    }
    v
}

/// Issues of the built-in checks the project enables, named by their check and with the
/// project's settings applied (like the host runs them), errors first.
pub fn run_builtin(prj: &Project, an: &Analysis) -> Vec<Issue> {
    let found = builtin().into_iter().filter(|c| c.runs(prj)).flat_map(|c| {
        (c.run)(prj, an).unwrap_or_default().into_iter().map(move |mut i| {
            i.check = c.name.clone();
            i
        })
    });
    let mut issues = openecraft_core::checks::apply_settings(prj, openecraft_core::frame::with_column_offsets(prj, || found.collect()));
    issues.sort_by_key(|i| i.severity);
    issues
}

/// The library items a standard can hold that the project uses, by kind and key, as far as the
/// check can tell one taken from further down: the plot frames of its pages. Macros and page
/// templates are copied where they are used; the plot style table has one key, so the first
/// standard holding it is the one it comes from.
fn used_library_keys(prj: &Project) -> std::collections::BTreeSet<(&'static str, String)> {
    let frames = (0..prj.pages.len()).map(|i| ("plot_frame", openecraft_core::frame::page_frame_name(prj, i).to_string()));
    let symbols = prj.pages.iter().flat_map(|p| &p.symbols).filter(|s| !s.sym.starts_with(openecraft_core::symlib::PREFIX)).map(|s| ("symbol", s.sym.clone()));
    frames.chain(symbols).collect()
}

/// Texts that cannot be read on the pages of the items (schematics, overviews, graphics), one
/// page at a time: a text of one item on a text of another, or on a wire, a line or the
/// graphics of another symbol, in the title block or outside the drawing area, or smaller than
/// the project asks for ([`openecraft_core::render::readability`]). Warnings, one per item and
/// the item it runs into; an error for a text below the least height.
fn check_readability(prj: &Project, idx: &Index, nets: &Netlist, open: &Netlist) -> Vec<Issue> {
    let limits = readability_limits(prj);
    (0..prj.pages.len()).flat_map(|page_i| readability_on(prj, idx, nets, open, page_i, limits)).collect()
}

/// The height of the capitals below which a text is warned of and the least one, and the
/// clearance between texts, mm: settings, whose outer levels are no part of the project.
fn readability_limits(prj: &Project) -> (f32, f32, f32) {
    use openecraft_core::settings::{min_text_height, min_text_height_floor, text_clearance};
    (min_text_height(prj), min_text_height_floor(prj), text_clearance(prj))
}

/// The readability warnings of one page ([`check_readability`]): the entry of a run on some pages.
fn readability_on(prj: &Project, idx: &Index, nets: &Netlist, open: &Netlist, page_i: usize, (min_height, floor, clearance): (f32, f32, f32)) -> Vec<Issue> {
    use openecraft_core::issue;
    use openecraft_core::geom::P;
    use openecraft_core::render::readability::{drawn, faults, findings, sheet, Clash, FaultKind};
    let mut v: Vec<Issue> = Vec::new();
    if let Some(page) = prj.pages.get(page_i).filter(|pg| matches!(pg.kind, PageKind::Schematic | PageKind::Overview | PageKind::Graphic)) {
        let d = drawn(prj, idx, nets, open, page_i);
        let found = findings(&d, clearance);
        let faults = faults(&d, &sheet(prj, page_i), min_height, floor);
        if found.is_empty() && faults.is_empty() {
            return v;
        }
        // Looked up once per page, not once per finding: a crowded page has many of both. The
        // first of items sharing an id is the one named (collected backwards, it is kept).
        let symbols: HashMap<u64, &SymbolInst> = page.symbols.iter().rev().map(|s| (s.id, s)).collect();
        let wires: HashMap<u64, &Wire> = page.wires.iter().rev().map(|w| (w.id, w)).collect();
        let numbers = openecraft_core::wirenum::wire_numbers(prj, open, Some(page_i));
        let number_of = |w: &Wire| numbers.get(&w.id).cloned().unwrap_or_default();
        let first_text: HashMap<(u64, bool), usize> = d.texts.iter().enumerate().rev().map(|(i, t)| ((t.owner, t.symbol), i)).collect();
        let wire = |(owner, symbol): (u64, bool)| if symbol { None } else { wires.get(&owner).copied() };
        // A symbol by its tag (an interruption point by its name), a wire by its number, any
        // other item by the text it draws; one without any by where the text is.
        let name = |(owner, symbol): (u64, bool), text: Option<usize>, at: P| {
            let tag = symbols.get(&owner).filter(|_| symbol).map(|s| if s.tag.is_empty() { s.label.clone() } else { s.tag.clone() });
            let number = wire((owner, symbol)).map(number_of);
            let drawn_text = text.or_else(|| first_text.get(&(owner, symbol)).copied()).map(|i| quoted(&d.texts[i].text));
            tag.into_iter().chain(number).chain(drawn_text).find(|n| !n.is_empty()).unwrap_or_else(|| openecraft_core::frame::reference(prj, page_i, at))
        };
        // The target holds the page: the same warning can only come twice on one page.
        let mut seen: BTreeSet<(u64, String)> = BTreeSet::new();
        for f in found {
            let (at, t) = (Some((page_i, f.item.0)), &d.texts[f.text]);
            let this = name(f.item, Some(f.text), t.at);
            let place = openecraft_core::frame::reference(prj, page_i, t.at);
            // Which text and what it runs into, not their names or places: the key stays when they are renamed or moved.
            let own = d.texts[..f.text].iter().filter(|o| (o.owner, o.symbol) == f.item).count();
            let by = format!("{own}|{}|{}", f.other.0, u8::from(f.other.1));
            let i = match f.clash {
                Clash::Text => issue!(Severity::Warning, at, "A text of {} overlaps a text of {}", this, name(f.other, f.other_text, t.at)),
                Clash::Near => issue!(Severity::Warning, at, "A text of {} is closer than {} mm to a text of {}", this, clearance, name(f.other, f.other_text, t.at)),
                Clash::Symbol => issue!(Severity::Warning, at, "A text of {} lies on the symbol {}", this, name(f.other, None, t.at)),
                Clash::Line => match wire(f.other).map(number_of).as_deref() {
                    Some("") => issue!(Severity::Warning, at, "A text of {} lies on a wire at {}", this, place),
                    Some(number) => issue!(Severity::Warning, at, "A text of {} lies on wire {}", this, number),
                    None => issue!(Severity::Warning, at, "A text of {} lies on a line at {}", this, place),
                },
            };
            if seen.insert((f.item.0, format!("{:?}", i.text))) {
                v.push(i.discriminated(by));
            }
        }
        for f in faults {
            let (at, t) = (Some((page_i, f.item.0)), &d.texts[f.text]);
            let this = name(f.item, Some(f.text), t.at);
            // Which text of the item, not its name, size or place: the key stays when they change.
            let own = d.texts[..f.text].iter().filter(|o| (o.owner, o.symbol) == f.item).count();
            let i = match f.kind {
                FaultKind::TitleBlock => issue!(Severity::Warning, at, "A text of {} runs into the title block", this),
                FaultKind::Outside => issue!(Severity::Warning, at, "A text of {} leaves the drawing area", this),
                FaultKind::Small => issue!(Severity::Warning, at, "A text of {} is {} mm high, less than {} mm", this, (t.size * 100.0).round() / 100.0, min_height),
                FaultKind::BelowFloor => issue!(Severity::Error, at, "A text of {} is {} mm high, less than the least height of {} mm", this, (t.size * 100.0).round() / 100.0, floor),
            };
            if seen.insert((f.item.0, format!("{:?}", i.text))) {
                v.push(i.discriminated(own.to_string()));
            }
        }
    }
    v
}

/// The first line of a text in quotes, shortened.
fn quoted(text: &str) -> String {
    const MAX: usize = 24;
    let line = text.lines().next().unwrap_or_default().trim();
    if line.chars().count() > MAX {
        format!("\"{}...\"", line.chars().take(MAX).collect::<String>())
    } else {
        format!("\"{line}\"")
    }
}

/// Library items the project uses (`used`) taken from a standard further down the list than
/// the first that has their kind (roadmap 3.6): an IEC plot frame or symbol in an NFPA project.
fn check_standards(prj: &Project, used: &std::collections::BTreeSet<(&'static str, String)>) -> Vec<Issue> {
    use openecraft_core::issue;
    prj.lower_standard_items(used)
        .into_iter()
        .map(|l| match l.kind {
            "symbol" => issue!(Severity::Warning, None, "Symbol {} is drawn as in standard {}, which comes after {} in the list of symbols or is not in it", l.key, l.standard, l.first),
            _ => issue!(Severity::Warning, None, "Plot frame {} comes from standard {}, further down the list than {}", l.key, l.standard, l.first),
        })
        .collect()
}

/// Problems of the 3D routing and frozen routes whose length changed.
fn check_routing(routing: &openecraft_core::routing3d::Routing) -> Vec<Issue> {
    let mut v: Vec<Issue> = routing
        .problems
        .iter()
        .map(|p| {
            let severity = match p.level {
                openecraft_core::routing3d::Level::Error => Severity::Error,
                openecraft_core::routing3d::Level::Warning => Severity::Warning,
                openecraft_core::routing3d::Level::Info => Severity::Info,
            };
            Issue::plain(severity, p.message.clone(), p.target)
        })
        .collect();
    if !routing.changes.is_empty() {
        v.push(openecraft_core::issue!(Severity::Info, None, "{} frozen routes changed their length", routing.changes.len()));
    }
    v
}

/// Part numbers of the project that differ only in case: one issue per group, the numbers in
/// the order of the parts. Their files are kept apart (`storage::part_file`), but a search or a
/// system that ignores case takes them for one part.
fn check_part_number_case(numbers: &[String]) -> Vec<Issue> {
    let mut groups: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for number in numbers {
        // Upper case first: `STRASSE` and `Straße` are one number where numbers are compared in upper case.
        let group = groups.entry(number.to_uppercase().to_lowercase()).or_default();
        if !group.contains(&number.as_str()) {
            group.push(number);
        }
    }
    let mut groups: Vec<Vec<&str>> = groups.into_values().filter(|g| g.len() > 1).collect();
    groups.sort_by_key(|g| numbers.iter().position(|n| n == g[0]));
    groups.into_iter().map(|g| openecraft_core::issue!(Severity::Warning, None, "The part numbers {} differ only in case", g.join(", "))).collect()
}

/// The foreign keys whose object is gone, as (system, foreign ID, object); nothing is
/// looked at when the project has no keys.
fn foreign_keys_without_object(prj: &Project) -> Vec<(String, String, u64)> {
    if prj.foreign_keys.is_empty() {
        return Vec::new();
    }
    let ids: std::collections::HashSet<u64> = prj.object_ids().into_iter().collect();
    prj.foreign_keys.iter().filter(|k| !ids.contains(&k.object)).map(|k| (k.system.to_string(), k.foreign.to_string(), k.object)).collect()
}

/// A key without its object is kept, so that the next import from the system knows the
/// object was deleted here; the check says so.
fn check_foreign_keys(keys: &[(String, String, u64)]) -> Vec<Issue> {
    keys.iter().map(|(system, foreign, _)| openecraft_core::issue!(Severity::Info, None, "The object with the ID {} of {} was deleted; remove the foreign key when the other system should forget it", foreign, system)).collect()
}

/// The number of project text lines without a translation, for each target language: all the
/// `translations` check reads, so that an edit that changes none of them leaves its issues. The source
/// language misses nothing, also when it is still among the targets (`translation::missing`).
fn untranslated(prj: &Project) -> Vec<(String, usize)> {
    let lines = openecraft_core::translation::source_lines(prj);
    let targets = prj.languages.targets.iter().filter(|l| **l != prj.languages.source);
    targets.map(|l| (l.clone(), lines.iter().filter(|line| prj.languages.lookup(line, l).is_none()).count())).collect()
}

/// Project texts without a translation into a target language.
fn check_translations(counts: &[(String, usize)]) -> Vec<Issue> {
    counts
        .iter()
        .filter(|(_, n)| *n > 0)
        .map(|(lang, n)| openecraft_core::issue!(Severity::Info, None, "{} texts are not translated into {}", n, openecraft_core::translation::language_name(lang)))
        .collect()
}

/// The open connection points of the netlist `nl`. A terminal that a jumper joins to others is fed
/// by it, so its free clamps are listed only with `on_jumpers` (check `jumpered_open_points`,
/// off by default) and the other open points only without (roadmap 2.21).
fn open_points(prj: &Project, nl: &Netlist, on_jumpers: bool) -> Vec<Issue> {
    let mut v = Vec::new();
    let mut unconnected: Vec<_> = nl.unconnected.clone();
    unconnected.sort();
    let jumpered = openecraft_core::strips::jumpered_terminals(prj);
    for &(pi, sid, pin) in &unconnected {
        if let Some((si, s)) = prj.pages[pi].symbols.iter().enumerate().find(|(_, s)| s.id == sid) {
            if openecraft_core::fluid::vents(prj, PinRef { page: pi, sym: si, pin }) {
                continue; // reported by the fluid check
            }
            let terminal = prj.symbol(&s.sym).filter(|d| s.func(d) == Func::Terminal && pin < d.pins.len());
            if (terminal.is_some() && jumpered.contains(&(pi, si))) != on_jumpers {
                continue;
            }
            // A free clamp beside a wired one on the same side of a terminal is no open end.
            if let Some(def) = terminal {
                if def.side_pins(def.pins[pin].pos.y > 0.0).iter().any(|&o| !unconnected.contains(&(pi, sid, o))) {
                    continue;
                }
            }
            let d = pin_designation(prj, PinRef { page: pi, sym: si, pin });
            v.push(openecraft_core::issue!(Severity::Warning, Some((pi, sid)), "Open connection point {} ({})", d, loc_str(prj, pi, s.pos)).discriminated(pin.to_string()));
        }
    }
    v
}

/// Project check ("Prüfläufe"): finds typical engineering mistakes.
pub fn check(prj: &Project, idx: &Index, nl: &Netlist) -> Vec<Issue> {
    let mut v = check_function_parts(prj);
    let placed = openecraft_core::parts::placed_kinds(prj);
    for tag in idx.sorted_tags() {
        let dev = &idx.devices[tag];
        let t = |l: &openecraft_core::index::Loc| Some((l.page, l.sym_id));
        if dev.mains.is_empty() && !dev.auxs.is_empty() {
            v.push(openecraft_core::issue!(Severity::Error, t(&dev.auxs[0]), "{}: auxiliary function(s) without main function", tag).discriminated(""));
        }
        let mains = mains_of_main_parts(prj, tag, &dev.mains);
        if mains.len() > 1 && !poles_of_one_device(prj, tag, &mains) {
            let found = openecraft_core::issue!(Severity::Error, t(&mains[1]), "{}: main function placed {} times", tag, mains.len()).discriminated(mains.len().to_string());
            let fix = if mains.len() == 2 { link_fix(prj, (mains[0].page, mains[0].sym_id), (mains[1].page, mains[1].sym_id)) } else { None };
            v.push(match fix { Some(fix) => found.fixed_by(fix), None => found });
        }
        v.extend(shared_points(prj, tag, &dev.mains, &dev.auxs));
        if let Some(l) = dev.boxes.first().filter(|_| dev.mains.is_empty()) {
            v.push(openecraft_core::issue!(Severity::Warning, t(l), "{}: device box extends or shows a device that is not placed", tag).discriminated(""));
        }
        if !dev.others.is_empty() {
            // Duplicate terminal numbers / PLC addresses / device connection points (plug
            // pins: see `plugs::problems`)
            let mut seen: HashMap<String, usize> = HashMap::new();
            let function_pins: Vec<&String> = dev.mains.iter().chain(&dev.auxs)
                .filter_map(|l| prj.pages[l.page].symbols.iter().find(|s| s.id == l.sym_id))
                .flat_map(|s| s.pins.iter()).filter(|d| !d.is_empty()).collect();
            let mut pins: Option<Vec<String>> = None;
            for l in &dev.others {
                let s = prj.pages[l.page].symbols.iter().find(|s| s.id == l.sym_id);
                let func = s.and_then(|s| prj.symbol(&s.sym).map(|d| s.func(&d)));
                if let Some(s) = s.filter(|_| !matches!(func, Some(Func::Plug(_)))) {
                    // Terminals by their key: the levels of one block are terminals of their own.
                    let designation = match func {
                        Some(Func::Connection) => s.pins.first().cloned().unwrap_or_default(),
                        Some(Func::Terminal) => prj.terminal_key(s),
                        _ => s.label.clone(),
                    };
                    if openecraft_core::device_boxes::is_view_point(prj, &prj.pages[l.page], s) {
                        if !pins.get_or_insert_with(|| openecraft_core::device_boxes::device_pins(prj, tag)).contains(&designation) {
                            v.push(openecraft_core::issue!(Severity::Warning, t(l), "{}: device box shows connection point '{}' that the device does not have", tag, designation).discriminated(designation.clone()));
                        }
                        continue;
                    }
                    let c = seen.entry(designation.clone()).or_default();
                    *c += 1 + usize::from(*c == 0 && func == Some(Func::Connection) && function_pins.contains(&&designation));
                    if *c == 2 {
                        v.push(openecraft_core::issue!(Severity::Warning, t(l), "{}: designation '{}' used more than once", tag, designation).discriminated(designation.clone()));
                    }
                }
            }
        }
        let data = prj.devices.get(tag);
        for r in data.map(|d| d.parts.as_slice()).unwrap_or(&[]) {
            if !prj.parts.iter().any(|p| p.number == r.number) && !prj.placeholder(&r.number) {
                let l = dev.mains.first().or(dev.others.first()).or(dev.auxs.first());
                v.push(openecraft_core::issue!(Severity::Error, l.and_then(t), "{}: part {} is not in the project parts (Parts management › synchronize)", tag, r.number).discriminated(r.number.clone()));
            }
        }
        // Function templates: more functions placed than the parts provide? Not known
        // yet while a part number is a template placeholder.
        let pending = data.is_some_and(|d| d.parts.iter().any(|r| prj.placeholder(&r.number)));
        let usage = openecraft_core::parts::usage_of(prj, None, tag, placed.get(tag.as_str()).map(Vec::as_slice).unwrap_or(&[]));
        let has_templates = usage.values().any(|(_, avail)| *avail > 0);
        if has_templates && !pending {
            for (kind, (placed, avail)) in &usage {
                if !matches!(kind, openecraft_core::parts::FnKind::Terminal | openecraft_core::parts::FnKind::PlugPin) && placed > avail {
                    let l = dev.mains.first().or(dev.auxs.first()).or(dev.others.first());
                    v.push(openecraft_core::issue!(Severity::Warning, l.and_then(t), "{}: {}× {} placed, assigned parts provide {}", tag, placed, tr(kind.title()), avail).discriminated(format!("{}|{placed}|{avail}", kind.title())));
                }
            }
        }
        let has_part = data.map(|d| !d.parts.is_empty()).unwrap_or(false);
        if !has_part && (!dev.mains.is_empty() || !dev.others.is_empty()) {
            let l = dev.mains.first().or(dev.others.first()).unwrap();
            v.push(openecraft_core::issue!(Severity::Info, t(l), "{}: no part assigned", tag).discriminated(""));
        }
    }
    for (name, locs) in &idx.interruptions {
        let label = &prj.pages[locs[0].page].symbols.iter().find(|s| s.id == locs[0].sym_id).unwrap().label;
        if locs.len() == 1 {
            v.push(openecraft_core::issue!(Severity::Warning, Some((locs[0].page, locs[0].sym_id)), "Interruption point '{}' has no counterpart", label).discriminated(""));
        } else if prj.xref.interruptions == InterruptionMode::Pairs {
            // In pairs the last point of an odd number has no partner.
            if let Some(l) = locs.iter().find(|l| idx.interruption_targets(prj, name, l.sym_id).is_empty()) {
                v.push(openecraft_core::issue!(Severity::Warning, Some((l.page, l.sym_id)), "Interruption point '{}' has no counterpart", label).discriminated(""));
            }
        }
    }
    for (pi, pg) in prj.pages.iter().enumerate() {
        let (w, h) = openecraft_core::frame::of_page(prj, pi).size();
        for s in &pg.symbols {
            let Some(def) = prj.symbol(&s.sym) else {
                v.push(openecraft_core::issue!(Severity::Error, Some((pi, s.id)), "Unknown symbol '{}'", s.sym));
                continue;
            };
            if def.func.has_tag() && s.tag.trim().is_empty() {
                v.push(openecraft_core::issue!(Severity::Error, Some((pi, s.id)), "{} without device tag on page {}", def.name, pg.name).discriminated(def.name.to_string()));
            }
            if !(0.0..=w).contains(&s.pos.x) || !(0.0..=h).contains(&s.pos.y) {
                let name = if s.tag.is_empty() { def.name.to_string() } else { s.tag.clone() };
                v.push(openecraft_core::issue!(Severity::Warning, Some((pi, s.id)), "{} lies outside page {}", name, pg.name).discriminated(""));
            }
        }
    }
    v.extend(open_points(prj, nl, false));
    for net in &nl.nets {
        if net.name.contains(" / ") {
            let target = net.pins.first().map(|p| (p.page, prj.pages[p.page].symbols[p.sym].id));
            v.push(openecraft_core::issue!(Severity::Error, target, "Short circuit between potentials {}", net.name));
        }
    }
    v.sort_by_key(|i| i.severity);
    v
}

fn check_function_parts(prj: &Project) -> Vec<Issue> {
    let mut issues = Vec::new();
    for (pi, page) in prj.pages.iter().enumerate() {
        for s in page.symbols.iter().filter(|s| !s.is_placement()) {
            if let Some(number) = s.values.get("function.part_number") {
                if s.selected_part_number(prj).is_none() {
                    issues.push(openecraft_core::issue!(Severity::Error, Some((pi, s.id)), "{}: selected part {} is no longer assigned to this device", s.tag, number).discriminated(number.clone()));
                }
            }
        }
    }
    issues
}

/// Accessories (auxiliary and signal contacts, …) only work attached to a part they
/// fit: one on a device without such a part is a mistake.
fn check_accessories(prj: &Project, idx: &Index) -> Vec<Issue> {
    openecraft_core::parts::loose_accessories(prj)
        .into_iter()
        .filter(|(tag, _)| !prj.devices.get(tag).is_some_and(|d| d.parts.iter().any(|r| prj.placeholder(&r.number))))
        .map(|(tag, number)| {
            let target = idx.devices.get(&tag).and_then(|d| d.mains.first().or(d.auxs.first()).or(d.others.first())).map(|l| (l.page, l.sym_id));
            openecraft_core::issue!(Severity::Warning, target, "{}: accessory {} fits none of the device's parts", tag, number).discriminated(number.clone())
        })
        .collect()
}

/// A part of a device without an accessory it does not work without (roadmap 2.22, decision 9).
fn check_required_accessories(prj: &Project, idx: &Index) -> Vec<Issue> {
    // Most projects have no part that requires an accessory: their devices are not walked.
    if !prj.parts.iter().chain(openecraft_core::parts::catalog()).any(|p| !p.required_accessories.is_empty()) {
        return Vec::new();
    }
    let mut issues = Vec::new();
    for (tag, data) in &prj.devices {
        for (of, number) in openecraft_core::parts::missing_required_accessories(prj, None, tag) {
            let part = data.parts.iter().find(|r| r.id == of).map_or("", |r| r.number.as_str());
            let target = idx.devices.get(tag.as_str()).and_then(|d| d.mains.first().or(d.auxs.first()).or(d.others.first())).map(|l| (l.page, l.sym_id));
            issues.push(openecraft_core::issue!(Severity::Warning, target, "{}: part {} lacks its required accessory {}", tag, part, number).discriminated(format!("{part} {number}")));
        }
    }
    issues
}

/// The component numbers of part `p` of the project, a variant's taken from its bases when it
/// has none of its own (roadmap 2.22).
fn assembly_components(prj: &Project, p: &openecraft_core::parts::Part) -> Vec<String> {
    let part = openecraft_core::parts::variant::resolve(p, &|n| openecraft_core::parts::stored_part(prj, None, n));
    part.components.iter().map(|c| c.number.clone()).collect()
}

/// A part of the project that contains itself through its assemblies (roadmap 2.22 PR 4): each
/// part on the way round is reported. `parts` holds the number and component numbers of each
/// part of the project; the built-in catalog gives the others.
fn check_assembly_cycles(parts: &[(String, Vec<String>)]) -> Vec<Issue> {
    let components = |number: &str| match parts.iter().find(|(n, _)| n == number) {
        Some((_, c)) => c.clone(),
        None => openecraft_core::parts::catalog().iter().find(|p| p.number == number).map(|p| p.components.iter().map(|c| c.number.clone()).collect()).unwrap_or_default(),
    };
    parts
        .iter()
        .filter_map(|(number, _)| {
            let mut way = openecraft_core::parts::assembly_cycle(number, &components)?;
            way.push(number.clone());
            Some(openecraft_core::issue!(Severity::Warning, None, "Part {} contains itself: {}", number, way.join(" > ")).discriminated(number.clone()))
        })
        .collect()
}

/// A part variant whose chain of bases comes back to it (roadmap 2.22 PR 5): each part on the
/// way round is reported. `parts` holds the number and base of each part of the project; the
/// built-in catalog gives the others.
fn check_variant_cycles(parts: &[(String, String)]) -> Vec<Issue> {
    use openecraft_core::parts::{catalog, variant, Part};
    let own: Vec<Part> = parts.iter().map(|(number, variant_of)| Part { number: number.clone(), variant_of: variant_of.clone(), ..Default::default() }).collect();
    let find = |n: &str| own.iter().find(|p| p.number == n).or_else(|| catalog().iter().find(|p| p.number == n));
    own.iter()
        .filter(|p| !p.variant_of.is_empty())
        .filter_map(|p| {
            let mut way = variant::cycle(&p.number, &find)?;
            way.push(p.number.clone());
            Some(openecraft_core::issue!(Severity::Warning, None, "Part {} is a variant of itself: {}", p.number, way.join(" > ")).discriminated(p.number.clone()))
        })
        .collect()
}

/// A function of a device: page, symbol id and whether it is a main function.
type FunctionAt = (usize, u64, bool);

/// Connection point designations of a device that two or more of its functions drawn the same way
/// (multi-line, single-line, …) use (EPLAN E-15-040): one message per set of functions, at the last of
/// them. Functions that are all main functions are left to "main function placed {} times".
fn shared_points(prj: &Project, tag: &str, mains: &[openecraft_core::index::Loc], auxs: &[openecraft_core::index::Loc]) -> Vec<Issue> {
    let mut users: BTreeMap<(&str, &str), Vec<FunctionAt>> = BTreeMap::new();
    // The designations in the order of the symbol that has them first.
    let mut order: HashMap<&str, usize> = HashMap::new();
    for (l, main) in mains.iter().map(|l| (l, true)).chain(auxs.iter().map(|l| (l, false))) {
        let Some(s) = prj.pages[l.page].symbols.iter().find(|s| s.id == l.sym_id) else { continue };
        let ty = openecraft_core::representation::symbol_type(prj, l.page, &s.sym).key;
        for (k, pin) in s.pins.iter().enumerate().filter(|(_, p)| !p.is_empty()) {
            order.entry(pin.as_str()).or_insert(k);
            let at = users.entry((ty, pin.as_str())).or_default();
            if !at.iter().any(|(_, id, _)| *id == s.id) {
                at.push((l.page, s.id, main));
            }
        }
    }
    let mut sets: BTreeMap<Vec<FunctionAt>, Vec<&str>> = BTreeMap::new();
    for ((_, pin), mut at) in users.into_iter().filter(|(_, at)| at.len() > 1) {
        at.sort();
        sets.entry(at).or_default().push(pin);
    }
    sets.into_iter()
        .filter(|(at, _)| !at.iter().all(|(.., main)| *main))
        .map(|(at, mut pins)| {
            pins.sort_by_key(|p| order.get(p).copied().unwrap_or(usize::MAX));
            let (page, id, _) = at[at.len() - 1];
            let mut pages: Vec<&str> = at.iter().map(|(p, ..)| prj.pages[*p].name.as_str()).collect();
            pages.dedup();
            let pins = pins.join("/");
            let found = openecraft_core::issue!(Severity::Error, Some((page, id)), "{}: connection points {} used by {} functions (pages {})", tag, pins, at.len(), pages.join(", "))
                .about(at.iter().map(|(_, o, _)| *o).filter(|o| *o != id).collect::<Vec<_>>())
                .discriminated(pins);
            let fix = if at.len() == 2 { link_fix(prj, (at[0].0, at[0].1), (at[1].0, at[1].1)) } else { None };
            match fix { Some(fix) => found.fixed_by(fix), None => found }
        })
        .collect()
}

/// The quick fix of a function drawn twice, `first` and `second` (page, id): the second drawing becomes a further
/// placement of the first (`link_placement`), drawn in multi-line its pair cross-reference; the first when only that
/// way round `link_placement` takes it (the second is wired). None when it takes neither, as for two kinds of contact
/// with the same connection points or two wired drawings.
fn link_fix(prj: &Project, first: (usize, u64), second: (usize, u64)) -> Option<openecraft_core::issue::Fix> {
    use openecraft_core::placements::{can_be_pair, can_link};
    let symbol = |(page, id): (usize, u64)| prj.pages[page].symbols.iter().find(|s| s.id == id);
    let (a, b) = (symbol(first)?, symbol(second)?);
    let pair = can_be_pair(prj, second.0, b, first.0, a);
    let ((page, id), (at, function)) = [(second, first), (first, second)].into_iter().find(|((_, id), (_, f))| can_link(prj, *id, *f))?;
    let text = if pair { tr_const!("Make the drawing on page {} a pair cross-reference of the function on page {}") } else { tr_const!("Make the drawing on page {} a further placement of the function on page {}") };
    let text = openecraft_core::issue::IssueText::Template { key: text, args: vec![prj.pages[page].name.clone(), prj.pages[at].name.clone()] };
    Some(openecraft_core::issue::Fix::with_ids(text, "link_placement", &[("id", id), ("function", function)]))
}

/// Several main functions of one device are its poles or channels drawn one by one
/// (a fuse holder per pole, a surge arrester per conductor, the fuses of a fuse
/// block): all of one kind, which its parts provide as often as they are placed.
/// The main functions of a device without those its accessories provide: the
/// undervoltage release and the motor operator of a circuit breaker are coils drawn
/// on their own, not a second circuit breaker.
fn mains_of_main_parts(prj: &Project, tag: &str, mains: &[openecraft_core::index::Loc]) -> Vec<openecraft_core::index::Loc> {
    let mut spare: HashMap<openecraft_core::parts::FnKind, usize> = HashMap::new();
    let refs = prj.devices.get(tag).map(|d| d.parts.as_slice()).unwrap_or_default();
    for r in refs {
        let Some(p) = openecraft_core::sizing::part(prj, &r.number).filter(|p| p.accessory) else { continue };
        for f in &p.functions {
            *spare.entry(f.kind).or_default() += r.quantity() as usize;
        }
    }
    let kind = |l: &openecraft_core::index::Loc| prj.pages[l.page].symbols.iter().find(|s| s.id == l.sym_id).and_then(|s| openecraft_core::functions::kind_of(prj, s));
    mains
        .iter()
        .filter(|l| match kind(l).and_then(|k| spare.get_mut(&k)).filter(|n| **n > 0) {
            Some(n) => {
                *n -= 1;
                false
            }
            None => true,
        })
        .cloned()
        .collect()
}

fn poles_of_one_device(prj: &Project, tag: &str, mains: &[openecraft_core::index::Loc]) -> bool {
    let kind = |l: &openecraft_core::index::Loc| prj.pages[l.page].symbols.iter().find(|s| s.id == l.sym_id).and_then(|s| openecraft_core::functions::kind_of(prj, s));
    let Some(first) = mains.first().and_then(kind) else { return false };
    let provided = openecraft_core::parts::available_functions(prj, None, tag).iter().filter(|f| f.kind == first).count();
    mains.iter().all(|l| kind(l) == Some(first)) && provided >= mains.len()
}

/// Panel layout checks: enclosures of mounting pages and unplaced devices; the
/// checks of the layout itself are the built-in plugin `panel_checks` (openecraft-api).
fn check_layout(prj: &Project) -> Vec<Issue> {
    let mut v = Vec::new();
    for (pi, pg) in prj.pages.iter().enumerate() {
        if let Some(id) = pg.kind.enclosure() {
            if !prj.layout.enclosures.iter().any(|e| e.id == id) {
                v.push(openecraft_core::issue!(Severity::Warning, Some((pi, 0)), "Page {}: its enclosure no longer exists", pg.name).about([pg.id]).discriminated(id.to_string()));
            }
        }
    }
    if prj.layout.enclosures.is_empty() {
        return v;
    }
    for d in panel::devices_to_place(prj) {
        let target = prj.pages.iter().enumerate().find_map(|(pi, pg)| pg.symbols.iter().find(|s| s.tag == d.tag).map(|s| (pi, s.id)));
        v.push(openecraft_core::issue!(Severity::Info, target, "{}: not placed in the panel layout", d.tag).discriminated(""));
    }
    v
}

/// Wires that end in empty space (not on a connection point or another wire). Ends
/// near the left or right edge of the drawing area are rails continued on the next
/// page and stay unreported.
fn check_open_wire_ends(prj: &Project) -> Vec<Issue> {
    const EDGE: f32 = 12.0;
    let mut v = Vec::new();
    for (pi, pg) in prj.pages.iter().enumerate().filter(|(_, pg)| prj.analysed(pg)) {
        let area = openecraft_core::frame::of_page(prj, pi).area();
        let at_edge = |x: f32| x - area.min.x <= EDGE || area.max.x - x <= EDGE;
        for (id, q) in openecraft_core::netlist::open_wire_ends(prj, pg).into_iter().filter(|(_, q)| !at_edge(q.x)) {
            v.push(openecraft_core::issue!(Severity::Warning, Some((pi, id)), "Wire ends open at {}", loc_str(prj, pi, q)).discriminated(wire_end(pg, id, q)));
        }
    }
    v
}

/// Which end of wire `id` lies at `q` (`a` or `b`): what tells the open ends of a wire apart in the key of a finding,
/// unlike their place or their order, which change when the wire moves or its other end is connected.
fn wire_end(pg: &Page, id: u64, q: openecraft_core::geom::P) -> &'static str {
    if pg.wires.iter().find(|w| w.id == id).is_some_and(|w| !w.a.same(q) && w.b.same(q)) { "b" } else { "a" }
}

/// The block properties whose format is estimated to take more steps than
/// [`openecraft_core::block_format::EXPENSIVE_STEPS`] (the budget of a format is five times that).
/// Reads the definitions only; PR 5 adds the set counts of the project to the declared reads.
fn check_expensive_formats(db: &openecraft_core::properties::Library) -> Vec<Issue> {
    let limit = openecraft_core::block_format::EXPENSIVE_STEPS;
    openecraft_core::block_format::expensive_in(db)
        .into_iter()
        .map(|(key, steps)| openecraft_core::issue!(Severity::Warning, None, "The format of {} takes about {} steps, more than {}", key, steps, limit))
        .collect()
}

/// One warning per property and level with values its definition no longer allows, each with the quick fix that
/// removes them all ([`openecraft_core::properties::remove_disallowed_values`]).
fn check_disallowed_values(found: &[(String, openecraft_core::properties::OverrideLevel, usize)]) -> Vec<Issue> {
    use openecraft_core::properties::OverrideLevel;
    let fix = || openecraft_core::issue::Fix::with_ids(openecraft_core::issue::IssueText::Template { key: tr_const!("Remove the property values at levels no longer allowed"), args: Vec::new() }, "remove_disallowed_values", &[]);
    found
        .iter()
        .map(|(key, level, n)| {
            let issue = match level {
                OverrideLevel::Project => openecraft_core::issue!(Severity::Warning, None, "{} keeps values for the project that its definition no longer allows ({} in all)", key, n),
                OverrideLevel::Function => openecraft_core::issue!(Severity::Warning, None, "{} keeps values in function definitions that its definition no longer allows ({} in all)", key, n),
                OverrideLevel::Object => openecraft_core::issue!(Severity::Warning, None, "{} keeps values on single objects that its definition no longer allows ({} in all)", key, n),
            };
            // The number changes as values come and go; the finding stays the same.
            issue.discriminated(format!("{key} {}", level.key())).fixed_by(fix())
        })
        .collect()
}

/// Lines a move of their device left open ([`openecraft_core::model::WireSettings::warn_moved`]),
/// one warning per line, until it ends at something again.
pub fn check_moved_lines(prj: &Project) -> Vec<Issue> {
    let mut v = Vec::new();
    for (pi, pg) in prj.pages.iter().enumerate().filter(|(_, pg)| !pg.moved_lines.is_empty()) {
        let open = openecraft_core::netlist::open_wire_ends(prj, pg);
        for m in &pg.moved_lines {
            if open.iter().any(|(id, q)| *id == m.wire && q.same(m.at)) {
                v.push(openecraft_core::issue!(Severity::Warning, Some((pi, m.wire)), "Line left open at {} after its device moved", loc_str(prj, pi, m.at)).discriminated(wire_end(pg, m.wire, m.at)));
            }
        }
    }
    v
}

/// Cable assignments, wire numbers and device tags.
pub fn check_wires(prj: &Project, nl: &Netlist, open: &Netlist) -> Vec<Issue> {
    let mut v = Vec::new();
    let mut tags: HashMap<&str, usize> = HashMap::new();
    for c in &prj.cables {
        *tags.entry(c.tag.as_str()).or_default() += 1;
        if c.tag.trim().is_empty() {
            v.push(openecraft_core::issue!(Severity::Error, None, "Cable without tag").about([c.id]));
        }
        if (!c.length.is_finite() || c.length <= 0.0)
            && openecraft_core::parts::find_part(prj, None, &c.part).is_some_and(|p| p.quantity_unit == "m")
        {
            v.push(openecraft_core::issue!(Severity::Warning, None, "{}: cable length is missing; material quantity is unknown", c.tag).about([c.id]).discriminated(""));
        }
    }
    for (tag, n) in tags.iter().filter(|(t, n)| **n > 1 && !t.is_empty()) {
        v.push(openecraft_core::issue!(Severity::Error, None, "Cable {} defined {} times", tag, n));
    }
    // Cable cores: known cable, listed core, one connection per core.
    let mut core_use: BTreeMap<(String, String), Vec<usize>> = BTreeMap::new();
    for (ni, net) in open.nets.iter().enumerate() {
        for (pi, id) in &net.wires {
            let Some(w) = prj.pages[*pi].wires.iter().find(|w| w.id == *id) else { continue };
            if w.cable.is_empty() {
                continue;
            }
            let at = Some((*pi, w.id));
            match prj.cable(&w.cable) {
                None => v.push(openecraft_core::issue!(Severity::Error, at, "Wire assigned to unknown cable {}", w.cable)),
                Some(_) if w.core.is_empty() => v.push(openecraft_core::issue!(Severity::Warning, at, "{}: wire without core designation", w.cable).discriminated("")),
                Some(c) if !c.core_list().contains(&w.core) => {
                    v.push(openecraft_core::issue!(Severity::Warning, at, "{}: core {} is not a core of the cable ({})", w.cable, w.core, c.cores).discriminated(w.core.clone()))
                }
                Some(_) => {}
            }
            let users = core_use.entry((w.cable.clone(), w.core.clone())).or_default();
            if !users.contains(&ni) {
                users.push(ni);
            }
        }
    }
    for ((cable, core), nets) in &core_use {
        if nets.len() > 1 && !core.is_empty() {
            let at = open.nets[nets[1]].wires.first().copied();
            v.push(openecraft_core::issue!(Severity::Error, at, "{}: core {} used for {} connections", cable, core, nets.len()).discriminated(core.clone()));
        }
    }
    // Wire numbers: one per connection (or wire), not shared by different potentials.
    let mut by_number: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
    let points = openecraft_core::conndef::Index::all(prj);
    let units = openecraft_core::wirenum::units(prj, open);
    for net in &units {
        let numbers = openecraft_core::wirenum::numbers_in(prj, &points, net);
        let at = net.wires.first().copied();
        // Those of points placed by hand are reported by `conflicting_definition_points`.
        let by_hand = || openecraft_core::conndef::definition_points_of(&points, &net.wires).iter().any(|c| !c.hidden && !c.number.is_empty());
        if numbers.len() > 1 && !by_hand() {
            v.push(openecraft_core::issue!(Severity::Warning, at, "Different wire numbers in one connection: {}", numbers.join(", ")));
        }
        let potential = net.pins.first().and_then(|p| nl.pin_net.get(&(prj.pages[p.page].symbols[p.sym].id, p.pin)).copied());
        let number = openecraft_core::wirenum::number_in(prj, &points, net);
        if let Some(pot) = potential.filter(|_| !number.is_empty()) {
            by_number.entry(number).or_default().insert(pot);
        }
    }
    // Feed-through terminals pass the number on: their sides carry one.
    for t in openecraft_core::wirenum::through(prj, &units) {
        let numbers: BTreeSet<String> = t.units.iter().map(|&u| openecraft_core::wirenum::number_in(prj, &points, &units[u])).filter(|n| !n.is_empty()).collect();
        if numbers.len() > 1 {
            let numbers: Vec<String> = numbers.into_iter().collect();
            v.push(openecraft_core::issue!(Severity::Warning, units[t.units[0]].wires.first().copied(), "Different wire numbers through the terminals of {}: {}", t.strip, numbers.join(", ")).discriminated(""));
        }
    }
    for (number, pots) in by_number.iter().filter(|(_, p)| p.len() > 1) {
        v.push(openecraft_core::issue!(Severity::Warning, None, "Wire number {} is used for {} different potentials", number, pots.len()));
    }
    // Device tags need a device name after the structure.
    for (pi, pg) in prj.pages.iter().enumerate() {
        for s in pg.symbols.iter().filter(|s| !s.tag.is_empty()) {
            if openecraft_core::structure::Dt::parse(&s.tag).name.is_empty() {
                v.push(openecraft_core::issue!(Severity::Error, Some((pi, s.id)), "{}: device tag without device name", s.tag).discriminated(""));
            }
        }
    }
    v
}

/// The core rows and shields of the cables: a row of a core the cable lacks, a core that carries a connection
/// not drawn, a connection carried by two cores and a group shield over a core the cable lacks.
fn check_cable_cores(prj: &Project, connections: &[openecraft_core::netlist::Connection]) -> Vec<Issue> {
    let drawn: BTreeSet<connection::ConnectionKey> = connections.iter().map(|c| c.key).collect();
    let mut carried: BTreeMap<connection::ConnectionKey, Vec<u64>> = BTreeMap::new();
    let mut v = Vec::new();
    for c in &prj.cables {
        let names = c.core_list();
        for r in &c.core_rows {
            if !names.contains(&r.name) {
                v.push(openecraft_core::issue!(Severity::Warning, None, "{}: core {} has data but is not a core of the cable", c.tag, r.name).about([c.id, r.id]).discriminated(r.id.to_string()));
            }
            let Some(key) = r.connection else { continue };
            if !drawn.contains(&key) {
                v.push(openecraft_core::issue!(Severity::Warning, None, "{}: core {} carries connection {}, which is not drawn", c.tag, r.name, key).about([c.id, r.id]).discriminated(r.id.to_string()));
            }
            carried.entry(key).or_default().push(r.id);
        }
        for s in c.shields.iter().filter(|s| s.extent == line::ShieldExtent::Group) {
            if s.cores.iter().any(|id| !c.core_rows.iter().any(|r| r.id == *id && names.contains(&r.name))) {
                v.push(openecraft_core::issue!(Severity::Warning, None, "{}: shield {} covers a core the cable does not have", c.tag, s.id).about([c.id, s.id]).discriminated(s.id.to_string()));
            }
        }
    }
    for (key, cores) in carried.iter().filter(|(_, cores)| cores.len() > 1) {
        v.push(openecraft_core::issue!(Severity::Error, None, "Connection {} is carried by {} cores", key, cores.len()).about(cores.iter().copied()).discriminated(key.to_string()));
    }
    v
}

/// Potential definitions and the colours / cross-sections of the connections.
fn check_potentials(prj: &Project, nl: &Netlist, open: &Netlist) -> Vec<Issue> {
    use openecraft_core::potentials::{is_protective, normalize_color, props_of, runs, sets_values, Source};
    let mut v = Vec::new();
    let mut names: HashMap<&str, usize> = HashMap::new();
    for d in &prj.potentials {
        *names.entry(d.name.as_str()).or_default() += 1;
    }
    for (name, n) in names.iter().filter(|(_, n)| **n > 1) {
        v.push(openecraft_core::issue!(Severity::Error, None, "Potential {} defined {} times", name, n));
    }
    if !prj.potentials.is_empty() {
        let mut undefined: BTreeMap<String, (usize, u64)> = BTreeMap::new();
        for (pi, pg) in prj.pages.iter().enumerate().filter(|(_, p)| prj.analysed(p)) {
            for s in &pg.symbols {
                let pot = prj.symbol(&s.sym).map(|d| s.func(&d) == Func::Potential).unwrap_or(false);
                if pot && !s.label.is_empty() && prj.potential(&s.label).is_none() {
                    undefined.entry(s.label.clone()).or_insert((pi, s.id));
                }
            }
        }
        for (name, at) in undefined {
            v.push(openecraft_core::issue!(Severity::Info, Some(at), "Potential {} has no definition (Connections › Potentials)", name));
        }
    }
    for (pi, pg) in prj.pages.iter().enumerate() {
        for w in pg.wires.iter().filter(|w| !w.class.is_empty() && prj.connection_class(&w.class).is_none()) {
            v.push(openecraft_core::issue!(Severity::Warning, Some((pi, w.id)), "Wire refers to unknown connection class {}", w.class));
        }
    }
    v.extend(check_pole_pairs(prj));
    // Each run of a connection: a value set on a wire reaches only the wires joined to it.
    let mut parts = Vec::new();
    for net in open.nets.iter().filter(|n| !n.fluid && !n.wires.is_empty()) {
        let wires = openecraft_core::wirenum::wires_of(prj, net);
        if wires.iter().any(|w| !w.cable.is_empty()) {
            continue;
        }
        if wires.iter().any(|w| sets_values(w)) {
            parts.extend(runs(prj, net).into_iter().map(|run| (net, std::borrow::Cow::Owned(run))));
        } else {
            parts.push((net, std::borrow::Cow::Borrowed(net)));
        }
    }
    for (net, run) in &parts {
        let Some(&(pi, wid)) = run.wires.first() else { continue };
        let at = Some((pi, wid));
        let p = props_of(prj, nl, run);
        if p.potential.contains(" / ") {
            continue;
        }
        let color = normalize_color(&p.color);
        if is_protective(prj, &p.potential) {
            if !color.is_empty() && color != "GNYE" {
                v.push(openecraft_core::issue!(Severity::Error, at, "Protective conductor {} with wire colour {} (must be GNYE)", p.potential, p.color));
            }
        } else if color == "GNYE" {
            let name = if p.potential.is_empty() { net.name.clone() } else { p.potential.clone() };
            v.push(openecraft_core::issue!(Severity::Error, at, "Wire colour GNYE is reserved for protective conductors ({})", name));
        }
        // Behind the poles of a device (a branch after its circuit breaker) a value of its
        // own is chosen for the branch, not a deviation from the potential.
        let Some(def) = prj.potential(&p.potential).filter(|_| !p.passed) else { continue };
        if p.color_source == Source::Manual && !def.color.is_empty() && color != normalize_color(&def.color) {
            v.push(openecraft_core::issue!(Severity::Warning, at, "{}: wire colour {} differs from the potential definition ({})", def.name, p.color, def.color));
        }
        let mm2 = openecraft_core::production::cross_section_mm2;
        if p.cross_section_source == Source::Manual && !def.cross_section.is_empty() && mm2(&p.cross_section) != mm2(&def.cross_section) {
            v.push(openecraft_core::issue!(Severity::Warning, at, "{}: cross-section {} differs from the potential definition ({})", def.name, p.cross_section, def.cross_section));
        }
    }
    v
}

/// Protective and switching devices whose function definition passes the potential on but has no
/// pair for the connection points of the symbol: the wires after them fall back to the project
/// default. One issue per definition and symbol, at the first device. Only an assigned definition
/// can miss them: the symbols of the built-in ones have their pairs. Single-line symbols have no
/// poles to pair.
fn check_pole_pairs(prj: &Project) -> Vec<Issue> {
    use openecraft_core::functions::{of_symbol, passes_potential_by_default, passes_through};
    use openecraft_core::parts::FnKind;
    let mut v = Vec::new();
    let mut seen: BTreeSet<(&str, &str)> = BTreeSet::new();
    for (pi, pg) in prj.pages.iter().enumerate().filter(|(_, p)| prj.analysed(p)) {
        for s in pg.symbols.iter().filter(|s| !s.is_placement() && !prj.function_of(s).function_def.is_empty()) {
            let protective = |k: FnKind| passes_potential_by_default(k) && !passes_through(k) && k != FnKind::CurrentTransformer;
            let Some(d) = of_symbol(prj, s).filter(|d| protective(d.kind) && d.passes_potential()) else { continue };
            let Some(def) = prj.symbol(&s.sym).filter(|def| def.pins.len() > 1 && def.category != openecraft_core::symbols::Category::SingleLine) else { continue };
            let paired = (0..def.pins.len()).any(|pin| openecraft_core::potentials::potential_partner(prj, s, pin).is_some());
            if !paired && seen.insert((d.key.as_str(), s.sym.as_str())) {
                v.push(openecraft_core::issue!(Severity::Warning, Some((pi, s.id)), "{}: function definition {} declares no pairs that fit the connection points, the potential stops there", s.tag, d.title()).discriminated(d.key.clone()));
            }
        }
    }
    v
}

/// Jumper links that are loose, run in a circle or have a kind their terminal does not take,
/// PLC addresses and symbolic addresses used more than once.
fn check_strips_and_plc(prj: &Project, nl: &Netlist) -> Vec<Issue> {
    use openecraft_core::strips::LinkProblem;
    let mut v = Vec::new();
    for strip in prj.strips.keys() {
        for p in openecraft_core::strips::link_problems(prj, strip) {
            v.push(match p {
                LinkProblem::Loose { key: Some(key), ids } => openecraft_core::issue!(Severity::Warning, None, "{}: a jumper of terminal {} ends at a terminal that is not on the strip", strip, key).about(ids).discriminated("loose"),
                LinkProblem::Loose { key: None, .. } => openecraft_core::issue!(Severity::Warning, None, "{}: a jumper joins no terminals of the strip", strip).discriminated(format!("{strip}|loose")),
                LinkProblem::Cycle { number, ids } => openecraft_core::issue!(Severity::Warning, None, "{}: the links of jumper {} run in a circle", strip, number).about(ids).discriminated("cycle"),
                LinkProblem::Refused { key, kind, id } => openecraft_core::issue!(Severity::Warning, None, "{}: terminal {} does not take jumpers of kind {}", strip, key, kind.code()).about([id]).discriminated(kind.code()),
            });
        }
        for j in openecraft_core::strips::strip_jumpers(prj, strip) {
            let Some(message) = j.problem_text(strip) else { continue };
            let severity = if j.problem == Some(openecraft_core::strips::JumperProblem::NoPart) { Severity::Info } else { Severity::Warning };
            v.push(Issue::plain(severity, message, None));
        }
        v.extend(openecraft_core::strips::level_problems(prj, strip).into_iter().map(|m| Issue::plain(Severity::Warning, m, None)));
    }
    for (addr, points) in openecraft_core::plc::duplicate_addresses(prj, nl) {
        let mut cards: Vec<&str> = points.iter().map(|p| p.card.as_str()).collect();
        cards.dedup();
        if cards.len() > 1 {
            v.push(openecraft_core::issue!(Severity::Error, Some((points[1].page, points[1].id)), "PLC address {} used on several cards: {}", addr, cards.join(", ")).discriminated(addr.to_string()));
        } else {
            v.push(openecraft_core::issue!(Severity::Error, Some((points[1].page, points[1].id)), "PLC address {} used {} times on card {}", addr, points.len(), cards[0]).discriminated(format!("{addr}|{}", points.len())));
        }
    }
    for (symbol, points) in openecraft_core::plc::duplicate_symbols(prj, nl) {
        let addresses: Vec<&str> = points.iter().map(|p| p.address.as_str()).collect();
        v.push(openecraft_core::issue!(Severity::Error, Some((points[1].page, points[1].id)), "Symbolic address {} used by {} points: {}", symbol, points.len(), addresses.join(", ")).discriminated(format!("symbol|{symbol}")));
    }
    v
}

/// Ducts above the fill limit (warning) or close to it (above 80 % of it, hint); too
/// small for their wires to lie side by side (error).
fn check_duct_fill(prj: &Project, fill: &[panel::DuctFill]) -> Vec<Issue> {
    let limit = prj.layout.duct_fill_limit;
    let mut v = Vec::new();
    for f in fill {
        let duct = prj.layout.enclosures[f.enclosure].item(f.duct);
        if let Some((width, depth)) = duct.map(panel::duct_inside) {
            if !panel::duct_lanes(width, depth, &f.diameters).1 {
                let at = fill_spot(prj, f);
                let name = &prj.layout.enclosures[f.enclosure].name;
                let message = tr_fmt!("{}: cable duct at {} mm too small: its {} wires cannot be routed side by side", name, format!("{:.0} / {:.0}", at.x, at.y), f.diameters.len());
                v.push(Issue::plain(Severity::Error, message, None));
                continue;
            }
        }
        let severity = if f.percent > limit {
            Severity::Warning
        } else if f.percent > 0.8 * limit {
            Severity::Info
        } else {
            continue;
        };
        let at = fill_spot(prj, f);
        let name = &prj.layout.enclosures[f.enclosure].name;
        let message = tr_fmt!(
            "{}: cable duct at {} mm filled {} % (limit {} %)",
            name,
            format!("{:.0} / {:.0}", at.x, at.y),
            format!("{:.0}", f.percent),
            format!("{limit:.0}")
        );
        v.push(Issue::plain(severity, message, None));
    }
    v
}

/// Enclosures that get too warm without cooling (rooms are not calculated).
fn check_climate(prj: &Project) -> Vec<Issue> {
    use openecraft_core::climate::Cooling;
    let mut v = Vec::new();
    for e in prj.layout.enclosures.iter().filter(|e| !e.is_room()) {
        let r = openecraft_core::climate::calculate(prj, e);
        if r.cooling != Cooling::None {
            // The kind of cooling, not the name of the enclosure or the translated text: the key stays after a rename and in every language.
            let kind = match r.cooling {
                Cooling::None => "",
                Cooling::Fan(_) => "fan",
                Cooling::HeatExchanger(_) => "heat_exchanger",
                Cooling::CoolingUnit(_) => "cooling_unit",
            };
            let found = openecraft_core::issue!(Severity::Warning, None, "{}: {} W power loss heat the enclosure to {} °C (highest {} °C): {} needed", e.name, format!("{:.0}", r.loss), format!("{:.0}", r.inside), format!("{:.0}", e.climate.inside_max), r.cooling.text());
            v.push(found.about([e.id]).discriminated(kind));
        }
    }
    v
}

/// Enclosures whose maker's part has a 3D model of another size, which the 3D view does
/// not use ([`panel::unused_model_size`]); at the enclosure's mounting layout page.
fn check_enclosure_models(prj: &Project) -> Vec<Issue> {
    let mm = |s: [f32; 3]| format!("{:.0} x {:.0} x {:.0}", s[0], s[1], s[2]);
    prj.layout
        .enclosures
        .iter()
        .filter_map(|e| {
            let size = panel::unused_model_size(prj, e)?;
            let target = prj.pages.iter().position(|pg| pg.kind.enclosure() == Some(e.id)).map(|pi| (pi, 0));
            let found = openecraft_core::issue!(Severity::Warning, target, "{}: the 3D model of {} is {} mm, the enclosure {} mm: it is not used, the 3D view shows plain walls", e.name, e.part, mm(size), mm([e.width, e.height, e.depth]));
            Some(found.about([e.id]).discriminated(format!("{}|{}|{}", e.part, mm(size), mm([e.width, e.height, e.depth]))))
        })
        .collect()
}

/// Hoses, fluid device groups, electro-fluid links, P&ID instruments and PCT loops of
/// the pre-planning.
fn check_fluid_and_process(prj: &Project, idx: &Index, open: &Netlist) -> Vec<Issue> {
    let fluid = openecraft_core::fluid::problems(prj, open).into_iter().chain(openecraft_core::electrofluid::problems(prj, idx)).map(|(severity, message, target)| Issue::plain(severity, message, target));
    let process = openecraft_core::process::problems(prj, idx).into_iter().map(|(message, warning, target)| Issue::plain(if warning { Severity::Warning } else { Severity::Info }, message, target));
    fluid.chain(process).collect()
}

/// Wires changed after they were wired, and problems reported from the workshop.
fn check_wiring_marks(prj: &Project, wiring: &[RoutedWire]) -> Vec<Issue> {
    let mut v = Vec::new();
    for w in wiring {
        match openecraft_core::wiring::status(prj, w) {
            openecraft_core::wiring::Status::Changed => v.push(openecraft_core::issue!(Severity::Warning, None, "Wire {} – {} changed after it was wired", w.from, w.to)),
            openecraft_core::wiring::Status::Problem => {
                let note = openecraft_core::wiring::mark_of(prj, w).map(|m| m.note.clone()).unwrap_or_default();
                v.push(openecraft_core::issue!(Severity::Warning, None, "Wiring problem {} – {}: {}", w.from, w.to, note));
            }
            _ => {}
        }
    }
    let stale = openecraft_core::wiring::stale(prj, wiring).len();
    if stale > 0 {
        v.push(openecraft_core::issue!(Severity::Info, None, "{} wiring marks belong to wires that no longer exist", stale));
    }
    v
}

/// Twin ferrules: each takes two wires of the same cross-section.
fn check_twin_ferrules(prj: &Project, ends: &openecraft_core::production::Ends) -> Vec<Issue> {
    use openecraft_core::production::{cross_section_mm2, Termination};
    let mut points: Vec<&str> = ends.points().collect();
    points.sort_by(|a, b| openecraft_core::model::natural_cmp(a, b));
    let mut v = Vec::new();
    for at in points {
        let wires = ends.wires_at(at);
        let twins: Vec<&(String, String)> = wires.iter().filter(|(o, _)| ends.kind(prj, at, o) == Termination::TwinFerrule).collect();
        if twins.is_empty() {
            continue;
        }
        if wires.len() > 2 {
            v.push(openecraft_core::issue!(Severity::Warning, None, "Twin ferrule at {}: {} wires end there, it takes two", at, wires.len()));
        } else if twins.len() < 2 {
            v.push(openecraft_core::issue!(Severity::Warning, None, "Twin ferrule at {} is not shared with a second wire", at));
        } else if cross_section_mm2(&twins[0].1) != cross_section_mm2(&twins[1].1) {
            v.push(openecraft_core::issue!(Severity::Warning, None, "Twin ferrule at {} joins wires of {} and {}", at, twins[0].1, twins[1].1));
        }
    }
    v
}

/// Wire ends of the panel that should get a ferrule, but no ferrule of the colour code
/// takes their cross-section: they are missing in the bill of materials.
fn check_ferrule_sizes(prj: &Project, ends: &openecraft_core::production::Ends, wiring: &[openecraft_core::panel::RoutedWire]) -> Vec<Issue> {
    use openecraft_core::production::Termination;
    let mut v = Vec::new();
    for w in wiring {
        for (at, to) in [(&w.from, &w.to), (&w.to, &w.from)] {
            let Some(t) = ends.end(prj, at, to, &w.cross_section).filter(|t| t.missing() && !t.shared) else { continue };
            match t.kind {
                Termination::Ferrule => v.push(openecraft_core::issue!(Severity::Warning, None, "No ferrule for {} at {} (wire to {})", w.cross_section, at, to)),
                Termination::TwinFerrule => v.push(openecraft_core::issue!(Severity::Warning, None, "No twin ferrule for {} at {} (wire to {})", w.cross_section, at, to)),
                _ => {}
            }
        }
    }
    v
}

/// The side of connection point `pin` of a terminal: 1 at the top (external), 2 at the
/// bottom (internal), also for terminals with more than one clamp a side.
fn terminal_side(def: &openecraft_core::symbols::SymbolDef, pin: usize) -> usize {
    usize::from(def.pins.get(pin).is_some_and(|p| p.pos.y > 0.0)) + 1
}

/// The clamp of connection point `pin` of a terminal as messages name it: its side
/// (`2`), and which clamp of the side where it has more than one (`2.1`).
fn clamp_name(def: &openecraft_core::symbols::SymbolDef, pin: usize) -> String {
    let side = terminal_side(def, pin);
    let pins = def.side_pins(side == 2);
    match pins.iter().position(|&p| p == pin) {
        Some(k) if pins.len() > 1 => format!("{side}.{}", k + 1),
        _ => side.to_string(),
    }
}

/// The connection point of a part at end `end` of a connection, if the part tells the
/// wires its clamp takes: where it is (`-A1:X80.1`, `X1:5 (2)` for the second side of
/// terminal 5) and the point.
fn clamp_at(prj: &Project, end: PinRef) -> Option<(String, openecraft_parts::ConnectionPoint)> {
    let s = &prj.pages[end.page].symbols[end.sym];
    let def = prj.symbol(&s.sym)?;
    if s.tag.is_empty() {
        return None;
    }
    let (parts, pin, at) = match def.func {
        Func::Potential | Func::Interruption => return None,
        Func::Terminal => {
            let side = terminal_side(&def, end.pin).to_string();
            let part = openecraft_core::strips::terminal_part(prj, &s.tag, openecraft_core::strips::is_pe_symbol(&s.sym))?;
            let at = format!("{}:{} ({})", s.tag, prj.terminal_key(s), clamp_name(&def, end.pin));
            (vec![part], side, at)
        }
        _ => {
            let pin = s.pins.get(end.pin).filter(|p| !p.is_empty())?.clone();
            (openecraft_core::parts::device_parts(prj, None, &s.tag), pin.clone(), format!("{}:{pin}", s.tag))
        }
    };
    let point = parts.iter().flat_map(|p| &p.connection_points).find(|c| c.pin == pin && c.has_wire_limits())?;
    Some((at, point.clone()))
}

/// Wires at the connection points of parts that tell the wires their clamps take (EPLAN
/// parts data): more wires than the clamp takes, conductors too thin or too thick.
fn check_clamp_wires(prj: &Project, conns: &[openecraft_core::netlist::Connection]) -> Vec<Issue> {
    use openecraft_core::production::cross_section_mm2;
    /// The point, the symbol showing it and the cross-sections of its wires.
    type Clamp = (openecraft_parts::ConnectionPoint, (usize, u64), Vec<String>);
    let mut points: BTreeMap<String, Clamp> = BTreeMap::new();
    for c in conns.iter().filter(|c| c.joint.is_empty()) {
        for end in [c.a, c.b] {
            if let Some((at, point)) = clamp_at(prj, end) {
                let target = (end.page, prj.pages[end.page].symbols[end.sym].id);
                points.entry(at).or_insert_with(|| (point, target, Vec::new())).2.push(c.cross_section.clone());
            }
        }
    }
    let mut v = Vec::new();
    for (at, (point, target, wires)) in points {
        let target = Some(target);
        // The point of its device without the tag (`X80.1`, `5 (2)`): the key stays when the device is renamed.
        let clamp = at.split_once(':').map_or(at.as_str(), |(_, c)| c).to_string();
        if point.max_wires > 0 && wires.len() > point.max_wires as usize {
            v.push(openecraft_core::issue!(Severity::Warning, target, "{}: {} wires end there, the connection point takes {}", at, wires.len(), point.max_wires).discriminated(format!("{clamp}|{}", wires.len())));
        }
        let mut seen = BTreeSet::new();
        for cs in wires {
            let Some(mm2) = cross_section_mm2(&cs) else { continue };
            if !seen.insert(cs.clone()) {
                continue;
            }
            if point.min_cross_section > 0.0 && mm2 < point.min_cross_section - 1e-4 {
                v.push(openecraft_core::issue!(Severity::Warning, target, "{}: a wire of {} mm² is thinner than the connection point takes (at least {} mm²)", at, mm2, point.min_cross_section).discriminated(format!("{clamp}|{cs}")));
            } else if point.max_cross_section > 0.0 && mm2 > point.max_cross_section + 1e-4 {
                v.push(openecraft_core::issue!(Severity::Warning, target, "{}: a wire of {} mm² is thicker than the connection point takes (at most {} mm²)", at, mm2, point.max_cross_section).discriminated(format!("{clamp}|{cs}")));
            }
        }
    }
    v
}

/// Terminals whose parts tell nothing about their clamps take one wire per connection
/// point: two wires at one side of such a terminal want a terminal with more connection
/// points, a jumper or a twin ferrule (hint at the terminal: drawings often show a
/// T at the terminal where the wires are joined elsewhere). Two wires sharing a twin
/// ferrule are fine.
fn check_terminal_clamps(prj: &Project, conns: &[openecraft_core::netlist::Connection], ends: &openecraft_core::production::Ends) -> Vec<Issue> {
    // The far ends of the wires at each clamp.
    let mut wires: BTreeMap<(usize, usize, usize), Vec<String>> = BTreeMap::new();
    for c in conns.iter().filter(|c| c.joint.is_empty()) {
        for (end, far) in [(c.a, c.b), (c.b, c.a)] {
            let s = &prj.pages[end.page].symbols[end.sym];
            if s.tag.is_empty() || prj.symbol(&s.sym).map(|d| s.func(&d)) != Some(Func::Terminal) || clamp_at(prj, end).is_some() {
                continue;
            }
            wires.entry((end.page, end.sym, end.pin)).or_default().push(pin_designation(prj, far));
        }
    }
    let mut v = Vec::new();
    for ((page, sym, pin), fars) in wires {
        let n = fars.len();
        if n < 2 {
            continue;
        }
        let here = pin_designation(prj, PinRef { page, sym, pin });
        if n == 2 && fars.iter().all(|f| ends.kind(prj, &here, f) == openecraft_core::production::Termination::TwinFerrule) {
            continue;
        }
        let s = &prj.pages[page].symbols[sym];
        let at = prj.symbol(&s.sym).map(|d| format!("{}:{} ({})", s.tag, prj.terminal_key(s), clamp_name(&d, pin))).unwrap_or_default();
        v.push(openecraft_core::issue!(Severity::Info, Some((page, s.id)), "{}: {} wires at one clamp of the terminal; use a terminal with more connection points, a jumper or a twin ferrule", at, n).discriminated(format!("{pin}|{n}")));
    }
    v
}

/// Items moved or changed after they were mounted, mounting problems and marks of
/// items that no longer exist.
fn check_mounting_marks(prj: &Project) -> Vec<Issue> {
    use openecraft_core::mounting::{self, Status};
    let mut v = Vec::new();
    for e in &prj.layout.enclosures {
        for it in &e.items {
            match mounting::status(prj, it) {
                // The item, not its title (its tag, translated) or the name of the enclosure: the key stays after a rename and in every language.
                Status::Changed => v.push(openecraft_core::issue!(Severity::Warning, None, "{}: {} changed after it was mounted", e.name, mounting::item_title(it)).about([it.id]).discriminated("")),
                Status::Problem => {
                    let note = mounting::mark_of(prj, it.id).map(|m| m.note.clone()).unwrap_or_default();
                    v.push(openecraft_core::issue!(Severity::Warning, None, "{}: mounting problem {}: {}", e.name, mounting::item_title(it), note).about([it.id]).discriminated(""));
                }
                _ => {}
            }
        }
    }
    let stale = mounting::stale(prj).len();
    if stale > 0 {
        v.push(openecraft_core::issue!(Severity::Info, None, "{} mounting marks belong to items that no longer exist", stale));
    }
    v
}

/// Assigned connections that no longer exist, harnesses without wires.
fn check_harnesses(prj: &Project, an: &Analysis) -> Vec<Issue> {
    let mut v = Vec::new();
    // The harness and the arguments after its tag, the first one: the key stays when the harness is renamed.
    let named = |i: Issue, id: Option<u64>| {
        let by = i.args()[1..].join("|");
        i.about(id).discriminated(by)
    };
    for (tag, [a, b]) in openecraft_core::harness::stale(prj, an) {
        let id = prj.harnesses.iter().find(|h| h.tag == tag).map(|h| h.id);
        v.push(named(openecraft_core::issue!(Severity::Warning, None, "Harness {}: connection {} – {} does not exist in the schematic", tag, a, b), id));
    }
    for h in &prj.harnesses {
        if !an.connections.iter().any(|c| c.harness == h.tag) {
            v.push(named(openecraft_core::issue!(Severity::Info, None, "Harness {} has no wires", h.tag), Some(h.id)));
        }
        use openecraft_core::harness::topology::Problem;
        for p in openecraft_core::harness::topology::problems(prj, an, h) {
            v.push(named(match p {
                Problem::DuplicateId(id) => openecraft_core::issue!(Severity::Error, None, "Harness {}: the id {} is used more than once", h.tag, id),
                Problem::UnknownNode(seg, node) => openecraft_core::issue!(Severity::Error, None, "Harness {}: segment {} ends at node {}, which does not exist", h.tag, seg, node),
                Problem::UnknownSegment(id, seg) => openecraft_core::issue!(Severity::Error, None, "Harness {}: {} lies on segment {}, which does not exist", h.tag, id, seg),
                Problem::OutOfRange(id) => openecraft_core::issue!(Severity::Warning, None, "Harness {}: the location of {} is outside the segment (0 … 1)", h.tag, id),
                Problem::ConnectorWithoutNode(dev) => openecraft_core::issue!(Severity::Warning, None, "Harness {}: connector {} is at no node of the topology", h.tag, dev),
                Problem::NotRouted(number, a, b) => openecraft_core::issue!(Severity::Warning, None, "Harness {}: wire {} ({} – {}) has no way through the segments", h.tag, number, a, b),
                Problem::BendRadius(node, r, min) => openecraft_core::issue!(Severity::Warning, None, "Harness {}: bend radius {} mm at node {} is below the smallest bend radius {} mm of the bundle", h.tag, format!("{r:.0}"), node, format!("{min:.0}")),
            }, Some(h.id)));
        }
    }
    v
}

#[cfg(test)]
mod tests;
