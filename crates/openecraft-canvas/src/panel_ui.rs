//! Panel layout workspace: enclosure navigator, 2D mounting plate editor, 3D view
//! and property editor.

use openecraft_core::engine::CopyOnWrite;
use openecraft_core::panel::fastening::FasteningExt;
use openecraft_core::panel::placement::AnchorExt;
use openecraft_core::production::SheetExt;
use openecraft_core::panel::OpeningExt;
use openecraft_core::panel::macros::PanelMacroExt;
use openecraft_core::panel::EnclosureExt;
use openecraft_i18n::{tr, tr_const, tr_fmt};
use openecraft_ui::icons::{self, Icon};
use openecraft_ui::part_editor::PartDrag;
use openecraft_ui::ui_kit;
use crate::commands::Cmd;
use crate::editor::{EguiDraw, Palette};
use crate::gestures::{MouseAction, Role};
use crate::shortcuts::Action;
use openecraft_core::geom::{p, P};
use openecraft_core::model::{natural_cmp, Project};
use openecraft_core::panel::{self, Align, Anchor, Enclosure, Face, Fastening, ItemKind, Opening, PanelItem, SitePlace, PLATE_THICKNESS};
use openecraft_core::parts::{self, PartsDb};
use openecraft_core::parts::vec3::Orbit;
use openecraft_core::render::{self, Draw, Ink};
use openecraft_core::analysis::Analysis;
use openecraft_core::routing3d;
use openecraft_core::potentials::Palette as WireColors;
use egui::{vec2, Color32, Key, PointerButton, Pos2, Rect, RichText, Sense, Shape, Stroke, Vec2};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;
use view3d::default_cam;

mod accessory_drop;
mod cross;
pub(crate) mod faces3d;
mod gpu3d;
mod instancing;
mod grips_ui;
mod text_mode;
mod menu_write;
mod nav3d;
mod new_enclosure;
mod plan;
mod planes_ui;
mod routing_ui;
mod scene3d;
pub mod site_plan;
mod site_tools;
mod terminations;
pub use menu_write::MenuWrite;
pub use new_enclosure::PartDrop;
pub use site_tools::SiteTool;

/// A roof picked in the 3D view: its building, its id and the point clicked on it in the
/// building's floor plan (mm); the layout properties show it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoofTarget {
    pub building: usize,
    pub roof: u64,
    pub at: [f32; 2],
}
mod view3d;

#[derive(Clone, Debug, PartialEq)]
pub enum Tool {
    Select,
    Rail,
    Duct,
    Busbar,
    Cutout,
    PlaceDevice(String),
    /// Accessory of this part.
    Accessory(String),
    /// 3D macro of this name.
    Macro(String),
    /// Routing path over the mounting plate: click the corners.
    RoutingPath,
    /// Routing reservation over the mounting plate: click two corners.
    Reservation,
    /// Pipe run on a wall, the ceiling or the floor of a room: click the corners.
    PipeRun,
    /// Walls of a room in its floor plan: click the corners.
    Walls,
    /// Door or window in a wall of a room: click where it goes.
    Opening(Opening),
    /// Inner walls of a room in its floor plan: click their ends.
    InnerWalls,
    /// The copied items follow the pointer: a click places them.
    Paste,
    /// A mounting plane of this kind: a click on a face of the cabinet (in the 3D view
    /// or on the face shown) puts it in front of that face.
    Plane(panel::PlaneKind),
}

impl Tool {
    /// Item kind and default part of the profile tools.
    fn profile(&self) -> Option<(ItemKind, &'static str)> {
        match self {
            Tool::Rail => Some((ItemKind::Rail, panel::RAIL_PART)),
            Tool::Duct => Some((ItemKind::Duct, panel::DUCT_PART)),
            Tool::Busbar => Some((ItemKind::Busbar, panel::BUSBAR_PART)),
            _ => None,
        }
    }
}

/// The next corner of a line drawn at right angles: along the longer direction from
/// the last one.
fn ortho(last: Option<P>, q: P) -> P {
    match last {
        Some(l) if (q.x - l.x).abs() >= (q.y - l.y).abs() => p(q.x, l.y),
        Some(l) => p(l.x, q.y),
        None => q,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Front,
    ThreeD,
    /// Floor plan of a room.
    Plan,
}

/// File of an NC export: drawing (DXF, DWG) or drilling list (CSV).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NcFormat {
    Dxf,
    Dwg,
    Csv,
}

struct MoveDrag {
    start: P,
    originals: Vec<(u64, f32, f32)>,
    resize: Option<ProfileResize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ProfileEnd {
    Start,
    End,
}

struct ProfileResize {
    id: u64,
    end: ProfileEnd,
    original: PanelItem,
}

fn profile_end_hit(item: &PanelItem, q: P, tolerance: f32) -> Option<ProfileEnd> {
    if !matches!(item.kind, ItemKind::Rail | ItemKind::Duct) {
        return None;
    }
    let (start, end) = item.center_line();
    let (start_dist, end_dist) = (q.dist(start), q.dist(end));
    if start_dist.min(end_dist) > tolerance {
        None
    } else if start_dist <= end_dist {
        Some(ProfileEnd::Start)
    } else {
        Some(ProfileEnd::End)
    }
}

fn selected_profile<'a>(e: &'a Enclosure, selection: &BTreeSet<u64>, face: Face) -> Option<&'a PanelItem> {
    let mut profiles = selection.iter().filter_map(|id| {
        e.item(*id).filter(|i| i.face == face && matches!(i.kind, ItemKind::Rail | ItemKind::Duct))
    });
    let profile = profiles.next()?;
    profiles.next().is_none().then_some(profile)
}

fn resize_profile_end(item: &mut PanelItem, original: &PanelItem, end: ProfileEnd, coordinate: f32) {
    let coordinate = panel::snap(coordinate);
    if original.horizontal() {
        let start = original.x;
        let finish = original.x + original.w;
        match end {
            ProfileEnd::Start => {
                item.x = coordinate.clamp(finish - 5000.0, finish - 10.0);
                item.w = finish - item.x;
            }
            ProfileEnd::End => {
                item.x = start;
                item.w = coordinate.clamp(start + 10.0, start + 5000.0) - start;
            }
        }
    } else {
        let start = original.y;
        let finish = original.y + original.h;
        match end {
            ProfileEnd::Start => {
                item.y = coordinate.clamp(finish - 5000.0, finish - 10.0);
                item.h = finish - item.y;
            }
            ProfileEnd::End => {
                item.y = start;
                item.h = coordinate.clamp(start + 10.0, start + 5000.0) - start;
            }
        }
    }
}

/// Climate settings and result of an enclosure (IEC/TR 60890).
fn climate_section(ui: &mut egui::Ui, prj: &mut Project, ei: usize) {
    use openecraft_core::climate::{self, Cooling, Installation, Material};
    let result = climate::calculate(prj, &prj.layout.enclosures[ei]);
    let c = &mut prj.layout.enclosures[ei].climate;
    egui::CollapsingHeader::new(tr("Cooling estimate (IEC 60890)")).id_salt("climate").show(ui, |ui| {
        egui::Grid::new("pclimate").num_columns(2).spacing([10.0, 5.0]).show(ui, |ui| {
            ui.label(tr("Installation"));
            egui::ComboBox::from_id_salt("installation").selected_text(c.installation.title()).show_ui(ui, |ui| {
                for i in Installation::ALL {
                    ui.selectable_value(&mut c.installation, i, i.title());
                }
            });
            ui.end_row();
            ui.label(tr("Material"));
            egui::ComboBox::from_id_salt("material").selected_text(c.material.title()).show_ui(ui, |ui| {
                for m in Material::ALL {
                    ui.selectable_value(&mut c.material, m, m.title());
                }
            });
            ui.end_row();
            ui.label(tr("Ambient temperature"));
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut c.ambient_min).speed(0.5).range(-50.0..=80.0).clamp_existing_to_range(false).suffix(" °C"));
                ui.label("…");
                ui.add(egui::DragValue::new(&mut c.ambient_max).speed(0.5).range(-50.0..=80.0).clamp_existing_to_range(false).suffix(" °C"));
            });
            ui.end_row();
            ui.label(tr("Inside temperature"));
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut c.inside_min).speed(0.5).range(-50.0..=80.0).clamp_existing_to_range(false).suffix(" °C"));
                ui.label("…");
                ui.add(egui::DragValue::new(&mut c.inside_max).speed(0.5).range(-50.0..=80.0).clamp_existing_to_range(false).suffix(" °C"));
            });
            ui.end_row();
            ui.label(tr("Additional power loss"));
            ui.add(egui::DragValue::new(&mut c.extra_loss).speed(1.0).range(0.0..=100000.0).clamp_existing_to_range(false).suffix(" W"))
                .on_hover_text(tr("Power loss not covered by the parts (tech data Power loss: 7.5 W)"));
            ui.end_row();
            ui.label(tr("Altitude"));
            ui.add(egui::DragValue::new(&mut c.altitude).speed(10.0).range(0.0..=5000.0).clamp_existing_to_range(false).suffix(" m")).on_hover_text(tr("Thinner air needs more air flow"));
            ui.end_row();
            ui.label(tr("Relative humidity"));
            ui.add(egui::DragValue::new(&mut c.humidity).speed(1.0).range(0.0..=100.0).clamp_existing_to_range(false).suffix(" %")).on_hover_text(tr("At the highest ambient temperature; the heater keeps the dew point. 0 = not considered"));
            ui.end_row();
            ui.label("");
            ui.checkbox(&mut c.sealed, tr("Keep the degree of protection")).on_hover_text(tr("No filter fans: an air/air heat exchanger or a cooling unit"));
            ui.end_row();
            ui.label(tr("Power loss"));
            ui.label(format!("{:.0} W", result.loss));
            ui.end_row();
            ui.label(tr("Effective surface"));
            ui.label(format!("{:.2} m²", result.surface));
            ui.end_row();
            ui.label(tr("Inside without cooling"));
            let hot = result.cooling != Cooling::None;
            let text = format!("{:.1} °C", result.inside);
            if hot {
                ui.colored_label(crate::style::lock(), text);
            } else {
                ui.label(text);
            }
            ui.end_row();
            ui.label(tr("Cooling"));
            ui.label(result.cooling.text());
            ui.end_row();
            ui.label(tr("Heating"));
            ui.label(if result.heating > 0.0 { format!("{:.0} W", result.heating) } else { "–".into() });
            ui.end_row();
            if let Some(d) = result.dew_point {
                ui.label(tr("Dew point"));
                ui.label(format!("{d:.1} °C"));
                ui.end_row();
            }
        });
        if result.open {
            ui.weak(tr("Open mounting assembly: no enclosure walls, the devices give off their heat to the room air (no IEC/TR 60890 calculation)"));
        }
        if !result.without_data.is_empty() {
            ui.weak(tr_fmt!("Without power loss data: {}", result.without_data.join(", ")));
        }
    })
    .header_response
    .on_hover_text(tr("An estimate for sizing fans and coolers (linear heat balance), not the temperature-rise verification of IEC 61439-1, 10.10"));
}

/// The ratings of the assembly (IEC 61439) the enclosure belongs to: those of the left
/// enclosure of its line-up.
fn ratings_section(ui: &mut egui::Ui, prj: &mut Project, ei: usize) {
    use openecraft_core::assembly;
    let left = assembly::rated_enclosure(prj, ei);
    let lineup = panel::lineup_of(&prj.layout, ei).len() > 1;
    let r = &mut prj.layout.enclosures[left].ratings;
    let kilo = |ui: &mut egui::Ui, v: &mut f32, tip: String| {
        ui.add(egui::DragValue::new(v).speed(0.5).range(0.0..=300.0).clamp_existing_to_range(false).suffix(" kA")).on_hover_text(tip);
    };
    let header = egui::CollapsingHeader::new(tr("Assembly ratings (IEC 61439)")).id_salt("ratings").show(ui, |ui| {
        if lineup {
            ui.weak(tr("For the whole line-up"));
        }
        egui::Grid::new("pratings").num_columns(2).spacing([10.0, 5.0]).show(ui, |ui| {
            ui.label(tr("Rated current InA"));
            ui.add(egui::DragValue::new(&mut r.current).speed(1.0).range(0.0..=10000.0).clamp_existing_to_range(false).suffix(" A")).on_hover_text(tr("0 = not declared"));
            ui.end_row();
            ui.label(tr("Rated diversity factor"));
            ui.add(egui::DragValue::new(&mut r.diversity).speed(0.01).range(0.0..=1.0).clamp_existing_to_range(false).max_decimals(2))
                .on_hover_text(tr("0 = by the number of outgoing circuits (IEC 61439-2, table 101)"));
            ui.end_row();
            ui.label(tr("Rated short-time withstand current Icw"));
            ui.horizontal(|ui| {
                kilo(ui, &mut r.icw, tr("0 = not declared").to_string());
                ui.label(tr("for"));
                ui.add(egui::DragValue::new(&mut r.icw_time).speed(0.05).range(0.0..=3.0).clamp_existing_to_range(false).max_decimals(2).suffix(" s")).on_hover_text(tr("0 = 1 s"));
            });
            ui.end_row();
            ui.label(tr("Rated peak withstand current Ipk"));
            kilo(ui, &mut r.ipk, tr("0 = not declared").to_string());
            ui.end_row();
            ui.label(tr("Rated conditional short-circuit current Icc"));
            kilo(ui, &mut r.icc, tr("With a short-circuit protective device at or upstream of the incoming terminals; 0 = not declared").to_string());
            ui.end_row();
            ui.label(tr("Protective device up to"));
            ui.add(egui::DragValue::new(&mut r.icc_protection).speed(1.0).range(0.0..=10000.0).clamp_existing_to_range(false).suffix(" A"))
                .on_hover_text(tr("Largest rated current of the short-circuit protective device the Icc holds for; 0 = any"));
            ui.end_row();
            ui.label(tr("Degree of protection"));
            ui.add(egui::TextEdit::singleline(&mut r.ip).desired_width(80.0)).on_hover_text(tr("IEC 60529, e.g. IP54"));
            ui.end_row();
        });
    });
    header.header_response.on_hover_text(tr("Checked against the supply, the incoming and outgoing circuits and the short-circuit currents at the incoming terminals (check Assembly ratings)"));
}

/// Temperature-rise verification of an enclosure (IEC 61439-1, 10.10.4) with the
/// settings of IEC/TR 60890 it needs beside those of the cooling estimate.
fn temperature_rise_section(ui: &mut egui::Ui, prj: &mut Project, ei: usize) {
    use openecraft_core::climate::rise::{self, Method};
    let v = rise::verify(prj, &prj.layout.enclosures[ei]);
    let c = &mut prj.layout.enclosures[ei].climate;
    egui::CollapsingHeader::new(tr("Temperature-rise verification (IEC 61439-1)")).id_salt("temperature_rise").show(ui, |ui| {
        egui::Grid::new("prise").num_columns(2).spacing([10.0, 5.0]).show(ui, |ui| {
            ui.label(tr("Horizontal partitions"));
            ui.add(egui::DragValue::new(&mut c.partitions).range(0..=3).clamp_existing_to_range(false)).on_hover_text(tr("Partitions dividing the enclosure into compartments one above the other (IEC/TR 60890 factor d)"));
            ui.end_row();
            ui.label(tr("Air inlet"));
            ui.add(egui::DragValue::new(&mut c.inlet).speed(10.0).range(0.0..=10000.0).clamp_existing_to_range(false).suffix(" cm²"))
                .on_hover_text(tr("Ventilation openings for natural convection; 0 = none"));
            ui.end_row();
            ui.label(tr("Air outlet"));
            ui.add(egui::DragValue::new(&mut c.outlet).speed(10.0).range(0.0..=10000.0).clamp_existing_to_range(false).suffix(" cm²"))
                .on_hover_text(tr("At least 1.1 times the inlet"));
            ui.end_row();
            ui.label(tr("Method"));
            ui.label(v.method.title());
            ui.end_row();
            ui.label(tr("Power loss at 80 %"));
            ui.label(format!("{:.0} W", v.loss)).on_hover_text(tr_fmt!("{} W at the rated currents; every circuit at 80 % of its rated current", format!("{:.0}", v.rated_loss)));
            ui.end_row();
            if let Some((p, rise)) = v.permissible {
                ui.label(tr("Permissible power loss"));
                ui.label(match rise {
                    Some(k) => format!("{p:.0} W (Δt {k:.0} K)"),
                    None => format!("{p:.0} W"),
                });
                ui.end_row();
            }
            if let Some(calc) = v.calculation {
                ui.label(tr("Effective cooling surface"));
                ui.label(format!("{:.2} m²", calc.surface));
                ui.end_row();
                ui.label(tr("k / c / d / x"));
                ui.label(format!("{:.3} / {:.2} / {:.2} / {:.3}", calc.k, calc.c, calc.d, calc.x));
                ui.end_row();
                ui.label(tr("Air temperature rise"));
                ui.label(tr_fmt!("{} K at mid-height, {} K at the top", format!("{:.1}", calc.half), format!("{:.1}", calc.top)));
                ui.end_row();
            }
            ui.label(tr("Result"));
            match v.passed() {
                Some(true) => {
                    ui.label(tr("Verified"));
                }
                Some(false) => {
                    ui.colored_label(crate::style::lock(), tr("Not verified"));
                }
                None => {
                    ui.label(v.reason.map(tr).unwrap_or_default());
                }
            }
            ui.end_row();
        });
        if v.method == Method::Calculation {
            for d in v.devices.iter().filter(|d| d.too_warm()) {
                ui.colored_label(crate::style::lock(), tr_fmt!("{}: {} °C, limit {} °C", d.tag, format!("{:.0}", d.air), format!("{:.0}", d.limit)));
            }
            if v.calculation.is_some_and(|c| c.beyond_curves) {
                ui.weak(tr("Outside the curves of IEC/TR 60890: their last value is taken"));
            }
        }
        if !v.without_data.is_empty() {
            ui.weak(tr_fmt!("Without power loss data: {}", v.without_data.join(", ")));
        }
    })
    .header_response
    .on_hover_text(tr("Verification by calculation: a single compartment up to 630 A within the permissible power loss of the enclosure, up to 1600 A with the air temperature rise of IEC/TR 60890"));
}

/// Collision class chooser: any class, the built-in classes and the project's own.
fn class_combo(ui: &mut egui::Ui, id_source: &str, value: &mut String, custom: &[String]) {
    egui::ComboBox::from_id_salt(id_source).selected_text(panel::class_title(value)).width(100.0).show_ui(ui, |ui| {
        ui.selectable_value(value, "*".to_string(), panel::class_title("*"));
        for (k, _) in panel::CLASSES {
            ui.selectable_value(value, k.to_string(), panel::class_title(k));
        }
        for k in custom {
            ui.selectable_value(value, k.clone(), k.as_str());
        }
    });
}

/// Classes named on items or in rules that are not built in.
fn custom_classes(prj: &Project) -> Vec<String> {
    let mut v: Vec<String> = prj.layout.enclosures.iter().flat_map(|e| e.items.iter().map(|i| i.class.trim().to_ascii_lowercase())).collect();
    v.extend(prj.layout.checks.classes.iter().flat_map(|r| [r.a.clone(), r.b.clone()]));
    v.retain(|k| !k.trim().is_empty() && k.trim() != "*" && !panel::CLASSES.iter().any(|c| c.0 == k));
    v.sort();
    v.dedup();
    v
}

/// Rules and results of the layout checks of an enclosure: clearances, service
/// space, heights above the floor, collision classes, thermal and manufacturing.
fn checks_section(ui: &mut egui::Ui, prj: &mut Project, ei: usize, findings: &[panel::Finding]) {
    let temps = {
        let e = &prj.layout.enclosures[ei];
        panel::thermal::device_temperatures(prj, e, &panel::thermal::heat_map(prj, e))
    };
    let custom = custom_classes(prj);
    egui::CollapsingHeader::new(tr("Layout checks")).id_salt("checks").show(ui, |ui| {
        let e = &mut prj.layout.enclosures[ei];
        ui.horizontal(|ui| {
            let mut known = e.elevation.is_some();
            let tip = tr("Bottom of the enclosure (without plinth) above the floor; heights are checked when it is known or the enclosure stands on a plinth");
            if ui.checkbox(&mut known, tr("Height above floor")).on_hover_text(tip).changed() {
                e.elevation = known.then_some(0.0);
            }
            if let Some(h) = &mut e.elevation {
                ui.add(egui::DragValue::new(h).speed(5.0).range(0.0..=5000.0).clamp_existing_to_range(false).suffix(" mm"));
            }
        });
        let r = &mut prj.layout.checks;
        let row = |ui: &mut egui::Ui, label: &str, v: &mut f32, max: f32, suffix: &str, tip: &str| {
            ui.label(label);
            let resp = ui.add(egui::DragValue::new(v).speed(1.0).range(0.0..=max).clamp_existing_to_range(false).suffix(suffix));
            if !tip.is_empty() {
                resp.on_hover_text(tip);
            }
            ui.end_row();
        };
        let range = |ui: &mut egui::Ui, label: &str, a: &mut f32, b: &mut f32, tip: &str| {
            ui.label(label);
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(a).speed(5.0).range(0.0..=5000.0).clamp_existing_to_range(false));
                ui.label("…");
                ui.add(egui::DragValue::new(b).speed(5.0).range(0.0..=5000.0).clamp_existing_to_range(false).suffix(" mm"));
            })
            .response
            .on_hover_text(tip);
            ui.end_row();
        };
        ui.label(RichText::new(tr("Clearances")).strong());
        egui::Grid::new("pchecks_clear").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
            row(ui, tr("Gap between devices"), &mut r.device_gap, 200.0, " mm", tr("Mounting clearance side by side; parts add theirs (Clearance left / right)"));
            row(ui, tr("Distance to cable ducts"), &mut r.duct_gap, 200.0, " mm", tr("Wiring space between devices and ducts"));
            row(ui, tr("Distance to the plate edge"), &mut r.edge_distance, 200.0, " mm", "");
            row(ui, tr("Service space in front"), &mut r.service_space, 500.0, " mm", tr("Free space in front of every device on the plate up to the door; parts add theirs (Service space)"));
        });
        ui.label(RichText::new(tr("Heights above floor (IEC 60204-1)")).strong());
        egui::Grid::new("pchecks_height").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
            range(ui, tr("Devices"), &mut r.operating_min, &mut r.operating_max, tr("All devices between these heights (11.2.1); 0 … 0 switches the check off"));
            range(ui, tr("Actuators on the door"), &mut r.actuator_min, &mut r.actuator_max, tr("Recommended height of manual actuators (10.1.2)"));
            row(ui, tr("Terminals at least"), &mut r.terminal_min, 2000.0, " mm", "");
        });
        ui.label(RichText::new(tr("Thermal")).strong());
        egui::Grid::new("pchecks_thermal").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
            row(ui, tr("Air at devices at most"), &mut r.device_temperature, 150.0, " °C", tr("For parts without temperature data (Max temperature, Operating temperature); 0: not checked"));
            ui.label(tr("Stratification (factor c)"));
            ui.add(egui::DragValue::new(&mut r.stratification).speed(0.01).range(1.0..=2.0).clamp_existing_to_range(false)).on_hover_text(tr("Temperature rise at the roof against the middle (IEC/TR 60890)"));
            ui.end_row();
        });
        ui.label(RichText::new(tr("Manufacturing")).strong());
        egui::Grid::new("pchecks_mfg").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
            row(ui, tr("Web between holes"), &mut r.hole_web, 50.0, " mm", "");
            row(ui, tr("Hole to sheet edge"), &mut r.hole_edge, 50.0, " mm", "");
            row(ui, tr("Web at cutouts"), &mut r.cutout_web, 100.0, " mm", "");
            row(ui, tr("Shortest profile"), &mut r.min_profile, 500.0, " mm", tr("Rails, ducts and busbars shorter than this are hard to cut"));
            row(ui, tr("Stock length"), &mut r.stock_length, 10000.0, " mm", tr("For parts without Stock length; longer profiles have to be joined"));
            ui.label("");
            ui.checkbox(&mut r.busbars_in_totals, tr("Busbar systems in the duct and rail totals")).on_hover_text(tr("The report Duct and rail totals (stock bars) lists the bars of the busbar systems too"));
            ui.end_row();
        });
        ui.label(RichText::new(tr("Collision classes")).strong()).on_hover_text(tr("Distances between classes of items, or classes that may overlap"));
        let mut remove = None;
        egui::Grid::new("pchecks_classes").num_columns(5).spacing([6.0, 4.0]).show(ui, |ui| {
            for (i, c) in r.classes.iter_mut().enumerate() {
                class_combo(ui, &format!("cls_a{i}"), &mut c.a, &custom);
                class_combo(ui, &format!("cls_b{i}"), &mut c.b, &custom);
                ui.add_enabled(!c.ignore, egui::DragValue::new(&mut c.distance).speed(1.0).range(0.0..=1000.0).clamp_existing_to_range(false).suffix(" mm"));
                ui.checkbox(&mut c.ignore, tr("may overlap"));
                if icons::button(ui, Icon::Delete, tr("Delete")).clicked() {
                    remove = Some(i);
                }
                ui.end_row();
            }
        });
        if let Some(i) = remove {
            r.classes.remove(i);
        }
        if icons::text_button(ui, Icon::Plus, tr("Add rule")).clicked() {
            r.classes.push(panel::ClassRule::distance("power", "signal", 50.0));
        }
        if !temps.is_empty() {
            egui::CollapsingHeader::new(tr("Air temperature at the devices")).id_salt("ptemps").show(ui, |ui| {
                egui::Grid::new("ptemps_grid").striped(true).num_columns(3).show(ui, |ui| {
                    for t in &temps {
                        ui.label(RichText::new(&t.tag).monospace());
                        let text = format!("{:.0} °C", t.temperature);
                        if t.limit.is_some_and(|l| t.temperature > l) {
                            ui.colored_label(crate::style::error(), text);
                        } else {
                            ui.label(text);
                        }
                        ui.label(t.limit.map(|l| tr_fmt!("max. {} °C", format!("{l:.0}"))).unwrap_or_default());
                        ui.end_row();
                    }
                });
            });
        }
        if findings.is_empty() {
            ui.weak(tr("No problems found"));
        }
        for f in findings {
            let color = if f.severity == openecraft_core::issue::Severity::Info { ui.visuals().weak_text_color() } else { crate::style::lock() };
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(f.kind.title()).strong().color(color));
                ui.label(&f.message);
            });
        }
    });
}

/// Rectangular pattern of copies of the selection.
struct PatternDialog {
    nx: usize,
    ny: usize,
    px: f32,
    py: f32,
}

/// Enclosure accessories of the parts database, the project and the catalog.
fn accessory_parts(db: &PartsDb, prj: &Project) -> Vec<parts::Part> {
    let mut v: Vec<parts::Part> = Vec::new();
    for p in db.matching(|p| parts::mechanics::ACCESSORY_SUBGROUPS.contains(&p.subgroup.as_str())).chain(prj.parts.iter()).chain(parts::catalog()) {
        if parts::mechanics::ACCESSORY_SUBGROUPS.contains(&p.subgroup.as_str()) && !v.iter().any(|x| x.number == p.number) {
            v.push(p.clone());
        }
    }
    v.sort_by(|a, b| a.subgroup.cmp(&b.subgroup).then(natural_cmp(&a.number, &b.number)));
    v
}

/// Choice of the part for a rail, duct or busbar system: generic parts, then those of
/// the parts store and the project. Returns the part picked.
fn profile_part_combo(ui: &mut egui::Ui, id_source: &str, choices: &[panel::ProfileChoice], current: &str) -> Option<String> {
    let mut picked = None;
    egui::ComboBox::from_id_salt(id_source)
        .selected_text(current.trim_start_matches("GEN."))
        .width(150.0)
        .show_ui(ui, |ui| {
            for (generic, heading) in [(true, tr("Generic")), (false, tr("Parts store"))] {
                let list: Vec<&panel::ProfileChoice> = choices.iter().filter(|c| c.generic == generic).collect();
                if list.is_empty() {
                    continue;
                }
                ui.label(RichText::new(heading).weak());
                for c in list {
                    if ui.selectable_label(c.number == current, &c.number).on_hover_text(&c.description).clicked() {
                        picked = Some(c.number.clone());
                    }
                }
            }
        })
        .response
        .on_hover_text(tr("Part of the profile: generic types or parts from the parts store"));
    picked.filter(|p| p != current)
}

/// The item and the other members of its group (assembly).
fn with_group(e: &Enclosure, id: u64) -> Vec<u64> {
    let ids=match e.item(id).map(|i| i.group) {
        Some(g) if g != 0 => panel::group_members(e, g),
        _ => vec![id],
    };
    panel::mounted_items(e,&ids)
}

/// Placement along one axis: kind and distances.
fn align_editor(ui: &mut egui::Ui, id_source: &str, a: &mut Align) {
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt(id_source).selected_text(a.title()).width(90.0).show_ui(ui, |ui| {
            for k in Align::KINDS {
                if ui.selectable_label(a.same_kind(k), k.title()).clicked() && !a.same_kind(k) {
                    *a = k;
                }
            }
        });
        match a {
            Align::Free => {}
            Align::Start(v) | Align::Center(v) | Align::End(v) => {
                ui.add(egui::DragValue::new(v).speed(1.0).suffix(" mm"));
            }
            Align::Stretch(s, t) => {
                ui.add(egui::DragValue::new(s).speed(1.0));
                ui.add(egui::DragValue::new(t).speed(1.0).suffix(" mm"));
            }
        }
    });
}

pub struct PanelUi {
    pub enclosure: usize,
    /// The current enclosure is a room (walls and ceiling, no plate or door).
    pub in_room: bool,
    pub tool: Tool,
    pub view: View,
    /// Face shown in the front view (mounting plate or door).
    pub face: Face,
    /// The door is seen from the inside (mirrored).
    pub door_inside: bool,
    pub selection: BTreeSet<u64>,
    /// Items of the function selected in any view, drawn highlighted.
    pub linked: BTreeSet<u64>,
    /// Selected wire of the virtual wiring (from, to).
    pub selected_wire: Option<(String, String)>,
    pub show_wires: bool,
    /// Wires marked as wired in the wiring assistant (drawn green in 3D).
    pub done_wires: HashSet<(String, String)>,
    /// Items marked as mounted in the mounting assistant (drawn green in 3D).
    pub done_items: HashSet<u64>,
    /// The door is (being) opened in the 3D view.
    pub door_open: bool,
    /// Current opening angle of the door (radians), animated towards `door_open`.
    door_angle: f32,
    /// The swing frames are swung out of the cabinet in the 3D view (with the door open).
    pub frames_open: bool,
    /// Current angle of the swing frames (radians), animated towards `frames_open`.
    frame_angle: f32,
    /// The user's settings of the 3D view (stored by the application).
    pub prefs_3d: Prefs3d,
    /// Cable ducts coloured by their fill level.
    pub show_fill: bool,
    /// Estimated air temperature over the mounting plate.
    pub show_heat: bool,
    /// The 3D view shows the enclosures bayed to the current one as well.
    pub show_lineup: bool,
    /// The 3D view shows all enclosures at their places in the room.
    pub show_site: bool,
    /// The site (the root of the navigator) is shown instead of an enclosure: the site
    /// plan of the buildings, or all of the plant in the 3D view.
    pub site: bool,
    site_plan: site_plan::SitePlan,
    /// The tool of the site plan, the points it has taken, and the corner of the plot
    /// boundary dragged with the boundary before.
    pub site_tool: SiteTool,
    site_points: Vec<[f32; 2]>,
    site_drag: Option<(usize, Vec<[f32; 2]>)>,
    /// The building dragged in the edit mode of the site plan: its index, the point of
    /// the plant it was taken at and its place then; and the building under the pointer.
    site_move: Option<(usize, [f32; 2], panel::SitePlace)>,
    site_hover: Option<usize>,
    /// The 3D view of a room in a building shows the whole building: its rooms, floor
    /// slabs, stairs and roofs.
    pub show_building: bool,
    /// The installation zones of the rooms are shown, see-through.
    pub show_zones: bool,
    /// The floor plan on paper of a room's level is drawn under the room's floor plan.
    pub show_paper: bool,
    /// The walls and floors of the rooms are opened (seen through) to show the
    /// flush-mounted lines in them.
    pub open_walls: bool,
    /// The 3D view leaves out the walls between the eye and the inside of a room or
    /// enclosure.
    pub hide_front_walls: bool,
    /// The 3D view leaves out the ceilings of the rooms.
    pub hide_ceiling: bool,
    /// The 3D view leaves out the covers of the cable ducts.
    pub open_ducts: bool,
    /// The 3D view leaves out the modules of the PV arrays: their mounting is seen.
    pub hide_pv_modules: bool,
    /// The 3D view shows the modules of the PV arrays see-through: their wiring is seen.
    pub see_through_pv: bool,
    /// The PV array selected in the 3D view (its id): its properties are shown.
    pub selected_array: Option<u64>,
    /// The earth electrode, the lightning protection or the air-termination rod selected
    /// in the 3D view or the site plan (its building and what): its properties are shown.
    pub selected_earthing: Option<(usize, panel::lightning::Owner)>,
    /// The roof picked in the 3D view: the layout properties show it, a PV array or a roof
    /// window is added where it was clicked.
    pub selected_roof: Option<RoofTarget>,
    /// The buildings plugin is switched off: New building of the navigator is unavailable.
    pub buildings_off: bool,
    /// New building was clicked in the navigator: the application adds it with the
    /// command of the buildings plugin, then calls [`PanelUi::building_added`].
    pub new_building: bool,
    /// Opacity of the walls seen from the outside in the 3D view, 0 … 1.
    pub wall_opacity: f32,
    /// The 3D view is drawn by the graphics card where it can (set by the application).
    pub gpu_3d: bool,
    gpu: gpu3d::Gpu,
    /// What the 3D view shows, kept while it does not change.
    scene: Option<Arc<scene3d::Scene3d>>,
    /// The wires, cables and tubes of the 3D view laid out, and the layout being worked
    /// out on another thread.
    layouts: scene3d::Layouts,
    offset: Vec2,
    zoom: f32,
    fit_pending: bool,
    start: Option<P>,
    drag: Option<MoveDrag>,
    cam: Option<Orbit>,
    /// View the 3D camera glides to, and the camera as this frame left it.
    cam_goal: Option<(Orbit, Orbit)>,
    device_filter: String,
    new_enclosure: Option<new_enclosure::NewEnclosure>,
    /// The search of the last new enclosure dialog, kept for the next one.
    enclosure_filter: Option<parts::EnclosureFilter>,
    /// A part dropped into the navigator that the application imports from the parts
    /// server first (then [`PanelUi::drop_part`]).
    pub fetch_part: Option<PartDrop>,
    /// An enclosure of a parts list of the editor dropped into the navigator, to be made by the application as one
    /// undo step ([`PanelUi::drop_part_in`], [`PanelUi::enclosure_made`]).
    pub drop_enclosure: Option<PartDrop>,
    /// The part being dragged over the views, for the places it fits.
    dragged: accessory_drop::Dragged,
    pub status: String,
    /// A context menu asked for Delete completely ([`PanelUi::take_delete_request`]).
    delete_requested: bool,
    /// Requests for the application.
    pub goto_schematic: Option<String>,
    /// Show in schematic: what is selected (a double-click with [`PanelUi::double_click_other`]).
    pub show_schematic: bool,
    /// A double-click on what is selected shows it in the schematic (set by the
    /// application), instead of turning the 3D view to it.
    pub double_click_other: bool,
    pub add_page: Option<u64>,
    /// Parts management opened (to mark parts for wall mounting).
    pub open_parts: bool,
    /// The layout properties pane shown (context menu › Properties).
    pub open_properties: bool,
    /// Items copied in the layout (Ctrl+C), pasted with Ctrl+V.
    pub clip: Option<panel::PanelClip>,
    /// NC export of a sheet of an enclosure (a face or a leaf of the door).
    pub export: Option<(usize, panel::Sheet, NcFormat)>,
    pattern: Option<PatternDialog>,
    /// Name of the 3D macro being saved from the selection.
    save_macro: Option<String>,
    /// Saving it updates the placements of the macro of its name too.
    save_updates: bool,
    /// Gap between devices lined up on a rail.
    rail_gap: f32,
    /// Parts chosen for new rails, ducts and busbars (kind, on the door).
    profile_parts: HashMap<(ItemKind, bool), String>,
    /// Diameter of new cable passages.
    passage_diameter: f32,
    /// Corners of the routing path being drawn (plate coordinates).
    path_points: Vec<P>,
    /// New routing paths: height above the plate, width and kind.
    path_height: f32,
    path_width: f32,
    path_kind: routing3d::PathKind,
    /// What new reservations keep the space for.
    reserve_mode: routing3d::ReserveMode,
    /// Selected routed wire, cable or tube (its key).
    pub selected_route: Option<String>,
    /// A control point of the selected cable or tube being moved.
    control_drag: Option<routing_ui::ControlDrag>,
    /// The cable or tube right-clicked, for the entries of its control points in the
    /// context menu.
    route_menu: Option<routing_ui::RouteMenu>,
    /// The route whose control point was added or moved and the analysis then: the
    /// status tells why it is laid without them once it is routed again.
    control_watch: Option<(String, u64)>,
    /// The control points of the selected cable or tube in the last frame of the 3D view:
    /// where on the screen, where in view coordinates and how deep.
    handles_3d: Vec<(Pos2, routing_ui::Handle, [f32; 3], f32)>,
    /// The mounting plane selected in the 3D view (its id): it shows its grips there.
    selected_plane: Option<u64>,
    /// A grip of the selected plane dragged in the 3D view.
    plane_drag: Option<planes_ui::PlaneDrag>,
    /// Where the grips of the selected plane were drawn in the 3D view (on the screen,
    /// the grip, its point of the view and its depth), for the next press.
    plane_grips_3d: Vec<(Pos2, panel::PlaneGrip, [f32; 3], f32)>,
    /// Selected routing path or reservation (its id).
    selected_object: Option<u64>,
    /// The layout view is the document worked in: it takes the keys.
    pub keys_active: bool,
    /// Text mode of the front view (Edit › Text mode): the labels of the selected items.
    text: Option<text_mode::TextMode>,
    /// Text mode of the floor plan of the room with this index.
    plan_text: Option<(usize, crate::text_host::TextMode)>,
    /// Corners of the walls being drawn in the floor plan (x, z).
    wall_points: Vec<P>,
    plan_drag: Option<plan::PlanDrag>,
    /// A grip of the selected cutout, reservation or routing path being dragged.
    grip_drag: Option<grips_ui::GripDrag>,
    /// Line-up selected in the floor plan (its first cabinet).
    plan_cabinet: Option<usize>,
    /// Size of the 2D view in the last frame: a resized view keeps its centre.
    view_size: egui::Vec2,
    /// An enclosure or room with content waiting for the confirmation of its removal.
    confirm_remove: Option<usize>,
    /// Inner wall selected in the floor plan (its id).
    plan_inner: Option<u64>,
    /// Level selected in the navigator (its id): new rooms go onto it.
    nav_level: Option<u64>,
    /// Circuits of the generic heating circuit manifold chosen in the installation menu.
    manifold_circuits: usize,
    installation: InstallationPick,
    /// The part of the installation menu where it would go in the 3D view, for the
    /// pointer's place (part and place in 5 mm): its room and item, or why not.
    ghost: Option<Ghost>,
    /// The building chosen in the earthing menu (index).
    earthing_target: Option<usize>,
}

/// The tabs of the installation menu: title, what it holds and the subgroups of their
/// parts.
/// A part of the installation menu where it would go in the 3D view: the part and the
/// place (5 mm steps, height or -1), and the room and item there, or why not.
type Ghost = ((String, [i64; 3]), Result<(usize, PanelItem), String>);

const INSTALLATION: [(&str, &str, &[&str]); 5] = [
    (tr_const!("Outlets"), tr_const!("Socket outlets, data and antenna outlets"), &["Socket outlet", "Data outlet", "Antenna outlet"]),
    (tr_const!("Switches"), tr_const!("Switches, push buttons and room thermostats"), &["Switch", "Push button", "Blind switch", "Dimmer", "Glass push button", "Room thermostat"]),
    (tr_const!("Lights"), tr_const!("Ceiling lights, downlights and wall lights"), &["Luminaire", "Downlight", "Panel light", "Batten luminaire", "Wall light", "Emergency light"]),
    (tr_const!("Heating"), tr_const!("Heating elements, heating circuit manifolds and control boxes"), &["Room heater", "Towel radiator", "Infrared heating panel", "Sauna heater", "Heating circuit manifold", "Control box"]),
    (tr_const!("Boxes"), tr_const!("Junction boxes, device connection boxes for fixed equipment and smoke alarms"), &["Junction box", "Device connection box", "Smoke alarm"]),
];

/// Width of the installation menu, of its list and of the part picked beside it, points.
const INSTALLATION_WIDTH: f32 = 720.0;
const INSTALLATION_PART: f32 = 250.0;
const INSTALLATION_LIST: f32 = INSTALLATION_WIDTH - INSTALLATION_PART - 20.0;

/// What the installation menu shows: its tab, the search, the maker and the type
/// chosen, the part picked (its number), the protective device the socket outlets,
/// switches, lights and heating elements placed go into the schematic for (empty:
/// none; `None`: the first one) and the height of the part picked as shown last.
#[derive(Clone, Debug, Default)]
struct InstallationPick {
    tab: usize,
    search: String,
    maker: String,
    subgroup: String,
    focus: String,
    breaker: Option<String>,
    part_height: f32,
}

/// The parts of the catalogs shipped with OpenECraft, read once.
fn bundled_parts() -> &'static [parts::Part] {
    static PARTS: std::sync::OnceLock<Vec<parts::Part>> = std::sync::OnceLock::new();
    PARTS.get_or_init(|| parts::bundled::all().unwrap_or_default().into_iter().flat_map(|b| b.parts).collect())
}

/// A room or an enclosure dragged in the navigator (the drag payload): onto another
/// row it moves before or after it, a room onto a level onto that level.
#[derive(Clone, Copy, PartialEq, Debug)]
struct DraggedRow(usize);

/// A building dragged in the navigator (the drag payload): onto another one it moves
/// before or after it.
#[derive(Clone, Copy, PartialEq, Debug)]
struct DraggedBuilding(usize);

/// What was asked for in the enclosure tree of the navigator: a new room, a new
/// enclosure (in a room, index), a part dropped (into a room) or the covers of the
/// panels.
#[derive(Default)]
struct NavTree {
    new_room: bool,
    new_enclosure: Option<Option<usize>>,
    dropped: Option<(String, Option<usize>)>,
    /// The plastic covers of every panel fitted or taken off.
    covers: Option<bool>,
}

/// Marks a row of the navigator a dragged item can be dropped onto.
fn drop_highlight(ui: &egui::Ui, rect: Rect) {
    let v = ui.visuals();
    ui.painter().rect_filled(rect, 2.0, v.selection.bg_fill.gamma_multiply(0.4));
    ui.painter().rect_stroke(rect, 2.0, Stroke::new(1.5, v.selection.stroke.color), egui::StrokeKind::Inside);
}

/// Where a row dragged over `rect` goes: after it when the pointer is in its lower
/// half; the line it goes to is drawn.
fn drop_line(ui: &egui::Ui, rect: Rect) -> bool {
    let after = ui.ctx().pointer_latest_pos().is_some_and(|q| q.y > rect.center().y);
    let y = if after { rect.bottom() } else { rect.top() };
    ui.painter().hline(rect.x_range(), y, Stroke::new(2.0, ui.visuals().selection.stroke.color));
    after
}

/// What the navigator does with the levels of the buildings.
#[derive(Clone, Copy, PartialEq, Debug)]
enum NavAction {
    /// Selects the level for new rooms, or unselects it.
    Level(u64),
    NewRoomOn(u64),
    /// Puts a room onto a level.
    Put(usize, u64),
    /// Moves a row of the tree (room or enclosure) before another one, or after it.
    Move(usize, usize, bool),
    /// Moves a building before another one, or after it.
    MoveBuilding(usize, usize, bool),
    /// Takes a room out of its building.
    TakeOut(usize),
    /// Shows a room: in the 3D view when it is shown, otherwise its floor plan.
    Open(usize),
    /// Shows the site, with a building highlighted.
    Site(Option<usize>),
    NewBuilding,
    /// A level on top of a building, or below its lowest one (`true`).
    NewLevel(usize, bool),
    /// A tool of the site plan.
    SiteTool(SiteTool),
}

/// A heading of the navigator: the site, a building (index) or a level (id).
#[derive(Clone, Copy, PartialEq, Debug)]
enum Heading {
    Site,
    Building(usize),
    Level(u64),
}

impl Default for PanelUi {
    fn default() -> Self {
        PanelUi {
            enclosure: 0,
            in_room: false,
            tool: Tool::Select,
            view: View::Front,
            face: Face::Plate,
            door_inside: false,
            selection: BTreeSet::new(),
            linked: BTreeSet::new(),
            selected_wire: None,
            show_wires: true,
            done_wires: HashSet::new(),
            done_items: HashSet::new(),
            door_open: true,
            door_angle: DOOR_OPEN_ANGLE,
            frames_open: false,
            frame_angle: 0.0,
            prefs_3d: Prefs3d::default(),
            show_fill: true,
            show_heat: false,
            show_lineup: true,
            show_site: false,
            site: false,
            site_plan: site_plan::SitePlan::default(),
            site_tool: SiteTool::Select,
            site_points: Vec::new(),
            site_drag: None,
            site_move: None,
            site_hover: None,
            show_building: false,
            show_zones: false,
            show_paper: true,
            open_walls: false,
            hide_front_walls: false,
            hide_ceiling: false,
            open_ducts: false,
            hide_pv_modules: false,
            see_through_pv: false,
            selected_array: None,
            selected_earthing: None,
            selected_roof: None,
            buildings_off: false,
            new_building: false,
            wall_opacity: WALL_OPACITY,
            gpu_3d: false,
            gpu: gpu3d::Gpu::default(),
            scene: None,
            layouts: scene3d::Layouts::default(),
            offset: vec2(20.0, 20.0),
            zoom: 0.5,
            fit_pending: true,
            start: None,
            drag: None,
            cam: None,
            cam_goal: None,
            device_filter: String::new(),
            new_enclosure: None,
            enclosure_filter: None,
            fetch_part: None,
            drop_enclosure: None,
            dragged: None,
            status: String::new(),
            delete_requested: false,
            goto_schematic: None,
            show_schematic: false,
            double_click_other: false,
            add_page: None,
            open_parts: false,
            open_properties: false,
            clip: None,
            export: None,
            pattern: None,
            save_macro: None,
            save_updates: true,
            rail_gap: 0.0,
            profile_parts: HashMap::new(),
            passage_diameter: panel::PASSAGE_DIAMETER,
            path_points: Vec::new(),
            path_height: 50.0,
            path_width: 50.0,
            path_kind: routing3d::PathKind::Any,
            reserve_mode: routing3d::ReserveMode::Keepout,
            selected_route: None,
            control_drag: None,
            route_menu: None,
            control_watch: None,
            handles_3d: Vec::new(),
            selected_plane: None,
            plane_drag: None,
            plane_grips_3d: Vec::new(),
            selected_object: None,
            keys_active: true,
            text: None,
            plan_text: None,
            wall_points: Vec::new(),
            plan_drag: None,
            grip_drag: None,
            plan_cabinet: None,
            view_size: egui::Vec2::ZERO,
            confirm_remove: None,
            plan_inner: None,
            nav_level: None,
            manifold_circuits: 6,
            installation: InstallationPick::default(),
            ghost: None,
            earthing_target: None,
        }
    }
}

/// How a wire is drawn in the 3D view: in its own colour (IEC 60757 code or one of the
/// project's `palette`, the second colour of a two-colour code as a stripe), in the colour of the selection or of a
/// wired wire, dimmed while another wire is selected; with a least width in pixels
/// (otherwise its outer diameter in perspective).
pub(super) fn wire_look(palette: WireColors, code: &str, selected: bool, done: bool, other_selected: bool) -> (Color32, Option<Color32>, f32) {
    let rgb = |c: [u8; 3]| Color32::from_rgb(c[0], c[1], c[2]);
    let (own, stripe) = match palette.parts(code).as_slice() {
        [a] => (rgb(*a), None),
        [a, b] => (rgb(*a), Some(rgb(*b))),
        _ => (WIRE_COLOR, None),
    };
    if selected {
        (wire_highlight(), None, 3.5)
    } else if done {
        (if other_selected { WIRE_DONE.gamma_multiply(0.5) } else { WIRE_DONE }, None, 1.5)
    } else if other_selected {
        (own.gamma_multiply(0.3), stripe.map(|s| s.gamma_multiply(0.3)), 1.0)
    } else {
        (own, stripe, 1.5)
    }
}

/// Opacity of the walls seen from the outside in the 3D view, unless set otherwise.
pub const WALL_OPACITY: f32 = 0.6;

/// Drawing layer of enclosure walls that are seen from the outside.
const OUTER_WALLS: u8 = 6;

const WIRE_COLOR: Color32 = Color32::from_rgb(40, 110, 230);
const WIRE_DONE: Color32 = Color32::from_rgb(50, 170, 80);
/// Opening angle of the door in the 3D view, unless set otherwise (radians).
const DOOR_OPEN_ANGLE: f32 = 1.85;

/// Direction `v` (view coordinates) on leaf `leaf` of a door open by `angle`: the leaf
/// turns about its hinge edge, the left front edge or its right one (mirrored).
fn door_swing_dir(leaf: &panel::DoorLeaf, angle: f32, v: [f32; 3]) -> [f32; 3] {
    let (sin, cos) = angle.sin_cos();
    let turn = |v: [f32; 3]| [v[0] * cos - v[2] * sin, v[1], v[0] * sin + v[2] * cos];
    if leaf.hinge == panel::DoorHinge::Right {
        let r = turn([-v[0], v[1], v[2]]);
        [-r[0], r[1], r[2]]
    } else {
        turn(v)
    }
}

/// Point `q` (view coordinates) on leaf `leaf` of the door of `e`, open by `angle`.
fn door_swing(e: &Enclosure, leaf: &panel::DoorLeaf, angle: f32, q: [f32; 3]) -> [f32; 3] {
    let hinge_x = leaf.hinge_x();
    let r = door_swing_dir(leaf, angle, [q[0] - hinge_x, q[1], q[2] - e.depth]);
    [r[0] + hinge_x, r[1], r[2] + e.depth]
}

/// How far a swing frame swings out of the cabinet in the 3D view (radians).
const FRAME_OPEN_ANGLE: f32 = std::f32::consts::FRAC_PI_2;

/// The hinge line of a swing frame: its x and z (the hinge edge of the sheet at its
/// front) and whether it is the right edge.
type FrameHinge = (f32, f32, bool);

fn frame_hinge(e: &Enclosure, pl: &panel::MountingPlane) -> FrameHinge {
    let (lo, hi) = panel::sheet_box(e, pl);
    let right = pl.hinge == panel::DoorHinge::Right;
    (if right { hi[0] } else { lo[0] }, hi[2], right)
}

/// Direction `v` on a swing frame swung out by `angle`: like a leaf of the door about
/// its own hinge line.
fn frame_swing_dir(hinge: FrameHinge, angle: f32, v: [f32; 3]) -> [f32; 3] {
    let leaf = panel::DoorLeaf { hinge: if hinge.2 { panel::DoorHinge::Right } else { panel::DoorHinge::Left }, ..Default::default() };
    door_swing_dir(&leaf, angle, v)
}

/// Point `q` (x and z as in the enclosure, y up or down alike) on a swing frame swung
/// out by `angle`.
fn frame_swing(hinge: FrameHinge, angle: f32, q: [f32; 3]) -> [f32; 3] {
    let r = frame_swing_dir(hinge, angle, [q[0] - hinge.0, q[1], q[2] - hinge.1]);
    [r[0] + hinge.0, r[1], r[2] + hinge.1]
}

/// The middle of item `it` of `e` in view coordinates; on the door where it is with the
/// door open by `door_angle`.
fn item_middle(e: &Enclosure, it: &PanelItem, door_angle: f32) -> [f32; 3] {
    let (lo, hi) = panel::item_box(e, it);
    let at = [(lo[0] + hi[0]) / 2.0, e.height - (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0];
    if it.face != Face::Door {
        return at;
    }
    let leaves = panel::doors::leaves(e);
    door_swing(e, &leaves[panel::doors::leaf_of(e, it)], door_angle, at)
}
/// Opening angles of the door the user can choose (degrees).
pub const DOOR_ANGLES: std::ops::RangeInclusive<f32> = 90.0..=180.0;

/// The user's settings of the 3D view: how far the door opens, which way a drag orbits.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Prefs3d {
    /// Opening angle of the door (degrees, within [`DOOR_ANGLES`]).
    pub door_angle: f32,
    /// A drag to the side turns the view the other way round.
    pub invert_x: bool,
    /// A drag up or down tilts the view the other way round.
    pub invert_y: bool,
    /// The row of buttons at the top of the 3D view that switch its view settings.
    pub view_bar: bool,
}

impl Default for Prefs3d {
    fn default() -> Self {
        Prefs3d { door_angle: DOOR_OPEN_ANGLE.to_degrees().round(), invert_x: false, invert_y: false, view_bar: true }
    }
}

impl Prefs3d {
    /// The opening angle of the door (radians).
    pub fn door_open_angle(&self) -> f32 {
        let a = if self.door_angle.is_finite() { self.door_angle } else { DOOR_OPEN_ANGLE.to_degrees() };
        a.clamp(*DOOR_ANGLES.start(), *DOOR_ANGLES.end()).to_radians()
    }

    /// The drag `dl` (points) the way the camera orbits by it.
    pub fn orbit_drag(&self, dl: Vec2) -> Vec2 {
        vec2(if self.invert_x { -dl.x } else { dl.x }, if self.invert_y { -dl.y } else { dl.y })
    }
}
/// Selected wire and the devices it connects (same colour as potential highlighting).
const WIRE_HIGHLIGHT: Color32 = Color32::from_rgb(230, 40, 200);
/// The highlight colour of the user (`crate::env`), else [`WIRE_HIGHLIGHT`].
fn wire_highlight() -> Color32 {
    crate::env::highlight(WIRE_HIGHLIGHT)
}
/// Routing paths and reservations.
const PATH_COLOR: Color32 = Color32::from_rgb(220, 180, 40);
const RESERVE_COLOR: Color32 = Color32::from_rgb(220, 70, 60);

impl PanelUi {
    /// Findings of the layout checks of enclosure `ei`: those the analysis keeps, made
    /// again while a change of the layout is in progress (a drag).
    fn findings(&self, prj: &Project, an: &Analysis, ei: usize) -> Arc<Vec<panel::Finding>> {
        match prj.layout.enclosures.get(ei) {
            Some(e) if self.busy() => Arc::new(panel::validate(prj, e)),
            _ => an.layout_findings(prj, ei),
        }
    }

    /// The graphics card could not draw the 3D view: it is drawn by the processor.
    pub fn gpu_failed(&self) -> bool {
        self.gpu.failed()
    }

    /// The door of the 3D view is still turning to where it is to be.
    #[cfg(test)]
    fn door_turning(&self) -> bool {
        let target = if self.door_open { self.prefs_3d.door_open_angle() } else { 0.0 };
        (self.door_angle - target).abs() > 1e-3
    }

    /// True while a gesture is in progress (no undo step yet).
    pub fn busy(&self) -> bool {
        self.start.is_some() || self.drag.is_some() || !self.path_points.is_empty() || !self.wall_points.is_empty() || self.plan_drag.is_some() || self.site_move.is_some() || self.grip_drag.is_some() || self.plane_drag.is_some()
    }

    fn select_item(&mut self, id: u64) {
        self.selection = [id].into_iter().collect();
        self.selected_plane = None;
        self.selected_wire = None;
        self.selected_route = None;
        self.selected_array = None;
        self.selected_earthing = None;
        self.selected_roof = None;
    }

    /// Selects an earth electrode, the lightning protection or an air-termination rod of
    /// building `target.0`: its properties are shown.
    pub(super) fn select_earthing(&mut self, prj: &Project, target: (usize, panel::lightning::Owner)) {
        self.selection.clear();
        self.selected_wire = None;
        self.selected_route = None;
        self.selected_array = None;
        self.selected_roof = None;
        self.selected_earthing = Some(target);
        let Some(b) = prj.layout.buildings.get(target.0) else { return };
        self.status = match target.1 {
            panel::lightning::Owner::Electrode(id) => b.electrodes.iter().find(|e| e.id == id).map_or_else(String::new, |e| tr_fmt!("{} {} of building {}", tr(e.kind.title()), e.name, b.name)),
            panel::lightning::Owner::AirRod(id) => b.lightning.as_ref().and_then(|lp| lp.rods.iter().find(|r| r.id == id)).map_or_else(String::new, |r| tr_fmt!("{} {} of building {}", tr("Air-termination rod"), r.name, b.name)),
            panel::lightning::Owner::Lightning => tr_fmt!("Lightning protection of building {}", b.name),
        };
    }

    /// Selects a PV array (its id): its properties are shown.
    fn select_array(&mut self, prj: &Project, id: u64) {
        self.selection.clear();
        self.selected_wire = None;
        self.selected_route = None;
        self.selected_array = Some(id);
        self.selected_earthing = None;
        self.selected_roof = None;
        let Some(at) = panel::solar::find(&prj.layout, id) else { return };
        let Some(a) = panel::solar::array(&prj.layout, at) else { return };
        let n = panel::solar::module_count(a);
        let kw = panel::solar::peak_power(prj, a).map(|kw| format!("{kw:.2}"));
        self.status = match (at.roof.and_then(|(bi, _)| prj.layout.buildings.get(bi)), kw) {
            (Some(b), Some(kw)) => tr_fmt!("PV array {} of building {}: {} modules, {} kWp", a.name, b.name, n, kw),
            (Some(b), None) => tr_fmt!("PV array {} of building {}: {} modules", a.name, b.name, n),
            (None, Some(kw)) => tr_fmt!("Freestanding PV array {}: {} modules, {} kWp", a.name, n, kw),
            (None, None) => tr_fmt!("Freestanding PV array {}: {} modules", a.name, n),
        };
    }

    /// Selects a roof picked in the 3D view: the layout properties show it.
    fn select_roof(&mut self, prj: &Project, target: RoofTarget) {
        self.selection.clear();
        self.selected_wire = None;
        self.selected_route = None;
        self.selected_array = None;
        self.selected_earthing = None;
        self.selected_roof = Some(target);
        self.open_properties = true;
        let Some(b) = prj.layout.buildings.get(target.building) else { return };
        if let Some(r) = b.roofs.iter().find(|r| r.id == target.roof) {
            self.status = tr_fmt!("Roof {} of building {}: the layout properties add a PV array or a roof window where it was clicked", r.name, b.name);
        }
    }

    /// Selects an item with the other members of its assembly.
    fn select_assembly(&mut self, e: &Enclosure, id: u64) {
        self.selection = with_group(e, id).into_iter().collect();
        self.selected_wire = None;
        self.selected_route = None;
    }

    /// Copies the selected items without the devices (Ctrl+C), onto the system
    /// clipboard too.
    pub fn copy_selection(&mut self, ctx: &egui::Context, prj: &Project) {
        let Some(e) = prj.layout.enclosures.get(self.enclosure) else { return };
        let clip = panel::copy_items(e, &self.selection.iter().copied().collect::<Vec<_>>());
        self.status = match (clip.items.len(), clip.devices) {
            (0, 0) => return,
            (0, _) => tr("Devices are not copied: a device is placed once.").into(),
            (n, 0) => tr_fmt!("Items copied: {}", n),
            (n, d) => tr_fmt!("Items copied: {} (devices left out: {}, a device is placed once)", n, d),
        };
        if !clip.is_empty() {
            ctx.copy_text(clip.to_text());
            self.clip = Some(clip);
        }
    }

    /// Cuts the selected items (Ctrl+X): copied as by Copy, then removed with the
    /// items mounted on them; the devices go back to the devices to place.
    pub fn cut_selection(&mut self, ctx: &egui::Context, prj: &mut Project) {
        if let Some(cut) = self.cut_items(prj) {
            self.cut_done(ctx, cut);
        }
    }

    /// Removes the selected items with the items mounted on them from `prj` (the write of a cut); what was cut, none
    /// when nothing is selected.
    pub fn cut_items(&self, prj: &mut Project) -> Option<Cut> {
        let e = prj.layout.enclosures.get_mut(self.enclosure)?;
        let ids = panel::mounted_items(e, &self.selection.iter().copied().collect::<Vec<_>>());
        if ids.is_empty() {
            return None;
        }
        let clip = panel::copy_items(e, &ids);
        let devices = e.items.iter().filter(|i| ids.contains(&i.id) && i.kind == ItemKind::Device).count();
        panel::remove_items(e, &ids);
        Some(Cut { clip, devices })
    }

    /// After [`PanelUi::cut_items`]: the selection cleared, what was cut on the clipboard and said in the status.
    pub fn cut_done(&mut self, ctx: &egui::Context, cut: Cut) {
        let Cut { clip, devices } = cut;
        self.selection.clear();
        self.status = match (clip.items.len(), devices) {
            (0, d) => tr_fmt!("Devices back to the devices to place: {}", d),
            (n, 0) => tr_fmt!("Items cut: {}", n),
            (n, d) => tr_fmt!("Items cut: {} (devices back to the devices to place: {})", n, d),
        };
        if !clip.is_empty() {
            ctx.copy_text(clip.to_text());
            self.clip = Some(clip);
        }
    }

    pub fn can_paste(&self) -> bool {
        self.clip.as_ref().is_some_and(|c| !c.is_empty())
    }

    /// Ctrl+V: the copied items follow the pointer until a click places them.
    pub fn paste(&mut self) {
        if self.can_paste() {
            self.choose_tool(Tool::Paste);
        }
    }

    /// Places the copied items with the pointer at `q` in their middle; they become
    /// the selection.
    fn place_clip(&mut self, prj: &mut Project, db: &PartsDb, ei: usize, q: P) {
        let Some(clip) = self.clip.clone() else { return };
        for it in &clip.items {
            if db.get(&it.part).is_some() {
                parts::ensure_in_project(prj, db, &it.part);
            }
        }
        if clip.items.iter().any(|i| i.kind == ItemKind::Busbar) {
            parts::ensure_in_project(prj, db, openecraft_core::production::BUSBAR_HOLDER);
        }
        let ids = panel::paste_items(prj, ei, &clip, self.face, paste_corner(&clip, q));
        self.status = tr_fmt!("Items pasted: {}", ids.len());
        self.set_tool(Tool::Select);
        self.selection = ids.into_iter().collect();
        self.selected_wire = None;
        self.selected_route = None;
    }

    /// Removes the selected items from the layout: devices go back to the devices to
    /// place.
    fn remove_selection(&mut self, prj: &mut Project, ei: usize) {
        panel::remove_items(&mut prj.layout.enclosures[ei], &self.selection.iter().copied().collect::<Vec<_>>());
        self.selection.clear();
    }

    /// The context menu of the items in the front view.
    /// Entries of a context menu for the field grid and the joining frames of enclosure
    /// `ei`: an enclosure attached at the joining frame selected, the plastic covers of
    /// all its panels taken off or fitted.
    fn fittings_menu(&mut self, ui: &mut egui::Ui, prj: &mut CopyOnWrite<'_>, ei: usize) {
        if ei >= prj.layout.enclosures.len() {
            return;
        }
        let one = if self.selection.len() == 1 { self.selection.first().copied() } else { None };
        let frame = one.and_then(|id| panel::fit::joining_side(prj, ei, id).map(|side| (id, side)));
        let (on, off) = panel::fit::covers(prj, Some(ei));
        if frame.is_none() && on + off == 0 {
            return;
        }
        if let Some((id, side)) = frame {
            ui.menu_button(tr("Attach an enclosure here"), |ui| {
                let attached = |prj: &Project, at: usize| tr_fmt!("{} attached to {}", prj.layout.enclosures[at].name, prj.layout.enclosures[ei].name);
                if ui.button(tr("New enclosure like this one")).on_hover_text(tr("A new enclosure of the same part, bayed at this frame")).clicked() {
                    self.status = match panel::fit::attach_new_at_frame(prj.write(), ei, id) {
                        Ok(at) => attached(prj, at),
                        Err(e) => e,
                    };
                    ui.close();
                }
                // The other enclosures, not those standing there already.
                let (left, right) = panel::neighbours(&prj.layout, ei);
                let there = if side == Face::Right { right } else { left };
                let others: Vec<usize> = (0..prj.layout.enclosures.len()).filter(|&i| i != ei && Some(i) != there && !prj.layout.enclosures[i].is_room()).collect();
                if !others.is_empty() {
                    ui.separator();
                }
                for i in others {
                    if ui.button(prj.layout.enclosures[i].name.as_str()).clicked() {
                        self.status = match panel::fit::attach_at_frame(prj.write(), ei, id, i) {
                            Ok(()) => attached(prj, i),
                            Err(e) => e,
                        };
                        ui.close();
                    }
                }
            });
        }
        let tip = tr("The plastic covers of all panels of the field grid of this enclosure");
        if on > 0 && ui.button(tr("Take off all plastic covers")).on_hover_text(tip).clicked() {
            let n = panel::fit::set_covers(prj.write(), Some(ei), false);
            self.status = tr_fmt!("{} plastic covers taken off", n);
            ui.close();
        }
        if off > 0 && ui.button(tr("Fit all plastic covers")).on_hover_text(tip).clicked() {
            let n = panel::fit::set_covers(prj.write(), Some(ei), true);
            self.status = tr_fmt!("{} plastic covers fitted", n);
            ui.close();
        }
        ui.separator();
    }

    fn item_menu(&mut self, ui: &mut egui::Ui, prj: &mut CopyOnWrite<'_>, ei: usize, an: &Analysis) {
        self.control_menu(ui, prj, an);
        self.fittings_menu(ui, prj, ei);
        let any = !self.selection.is_empty();
        let cut = ui.add_enabled(any, egui::Button::new(tr("Cut")).shortcut_text("Ctrl+X")).on_hover_text(tr("Devices go back to the devices to place"));
        if cut.clicked() {
            self.cut_selection(ui.ctx(), prj.write());
            ui.close();
        }
        if ui.add_enabled(any, egui::Button::new(tr("Copy")).shortcut_text("Ctrl+C")).clicked() {
            self.copy_selection(ui.ctx(), prj);
            ui.close();
        }
        if ui.add_enabled(self.can_paste(), egui::Button::new(tr("Paste")).shortcut_text("Ctrl+V")).clicked() {
            self.paste();
            ui.close();
        }
        ui.separator();
        if self.view == View::Front && !self.site && ui.add_enabled(any, egui::Button::new(tr("Text mode")).shortcut_text("Shift+T")).on_hover_text(tr("Shows the labels of the selection to place, turn and format them")).clicked() {
            self.set_text_mode(prj, !self.text_mode());
            ui.close();
        }
        self.schematic_entry(ui);
        if ui.add_enabled(any, egui::Button::new(tr("Properties"))).clicked() {
            self.open_properties = true;
            ui.close();
        }
        let remove = ui.add_enabled(any, egui::Button::new(tr("Remove")).shortcut_text("Del")).on_hover_text(tr("Devices go back to the devices to place"));
        if remove.clicked() {
            self.remove_selection(prj.write(), ei);
            ui.close();
        }
        self.delete_completely_entry(ui);
    }

    fn select_wire(&mut self, key: (String, String)) {
        self.selected_wire = Some(key);
        self.selection.clear();
        self.selected_route = None;
    }

    /// Clears the selection: items, the wire and the cable or tube.
    fn deselect(&mut self) {
        self.selection.clear();
        self.selected_plane = None;
        self.plane_drag = None;
        self.selected_wire = None;
        self.selected_route = None;
        self.control_drag = None;
        self.selected_array = None;
        self.selected_earthing = None;
        self.selected_roof = None;
    }

    /// Index of the selected wire in the current analysis.
    fn wire_index(&self, an: &Analysis) -> Option<usize> {
        let key = self.selected_wire.as_ref()?;
        an.wiring.iter().position(|w| &w.key() == key)
    }

    /// Selects the next wire among `candidates` (cycling on repeated clicks).
    fn pick_wire(&mut self, an: &Analysis, candidates: &[usize]) {
        let current = self.wire_index(an);
        if let Some(i) = panel::next_candidate(candidates, current) {
            let w = &an.wiring[i];
            self.select_wire(w.key());
            self.status = if candidates.len() > 1 {
                let pos = candidates.iter().position(|c| *c == i).unwrap_or(0) + 1;
                tr_fmt!("Wire {} – {}  ({} of {} here, click again for the next)", w.from, w.to, pos, candidates.len())
            } else {
                tr_fmt!("Wire {} – {}  {} mm", w.from, w.to, format!("{:.0}", w.length))
            };
        }
    }

    fn hidden(&self, it: &PanelItem) -> bool {
        hidden_behind_door(self.door_inside, it)
    }

    /// Tools of the face shown: no rails or busbars on the door, cable ducts only on its
    /// inside, cutouts from the front; no busbars on the walls.
    fn tool_allowed(&self, t: &Tool) -> bool {
        if *t == Tool::PipeRun {
            return self.in_room;
        }
        // Mounting planes divide the inside of a cabinet.
        if matches!(t, Tool::Plane(_)) {
            return !self.in_room;
        }
        // Routing paths and reservations are drawn over the mounting plate.
        if matches!(t, Tool::RoutingPath | Tool::Reservation) {
            return self.face == Face::Plate;
        }
        if matches!(t, Tool::Walls | Tool::InnerWalls | Tool::Opening(_)) {
            return self.in_room;
        }
        // Rooms: rails, ducts, devices and wall-mounted parts on the walls and the ceiling.
        if self.in_room {
            return !matches!(t, Tool::Busbar | Tool::Cutout);
        }
        if self.face.is_wall() {
            return !matches!(t, Tool::Busbar);
        }
        !matches!(
            (self.face, self.door_inside, t),
            (Face::Door, _, Tool::Rail | Tool::Busbar) | (Face::Door, false, Tool::Duct) | (Face::Door, true, Tool::Cutout)
        )
    }

    /// Item kind and part of the profile tool on the face shown: the part chosen for it,
    /// otherwise the default (the door gets the smaller door duct).
    fn profile_here(&self) -> Option<(ItemKind, String)> {
        self.profile_here_for(&self.tool)
    }

    fn profile_here_for(&self, tool: &Tool) -> Option<(ItemKind, String)> {
        let (kind, default) = match tool.profile()? {
            (ItemKind::Duct, _) if self.face == Face::Door => (ItemKind::Duct, panel::DOOR_DUCT_PART),
            x => x,
        };
        let chosen = self.profile_parts.get(&(kind, self.face == Face::Door));
        Some((kind, chosen.cloned().unwrap_or_else(|| default.to_string())))
    }

    /// Part for the profiles of this kind placed from now on (on the face shown).
    fn choose_profile_part(&mut self, kind: ItemKind, part: &str) {
        self.profile_parts.insert((kind, self.face == Face::Door), part.to_string());
    }

    fn set_tool(&mut self, tool: Tool) {
        self.tool = tool;
        self.start = None;
        self.path_points.clear();
        self.wall_points.clear();
    }

    fn enclosure_index(&mut self, prj: &Project) -> Option<usize> {
        if prj.layout.enclosures.is_empty() {
            self.in_room = false;
            return None;
        }
        self.enclosure = self.enclosure.min(prj.layout.enclosures.len() - 1);
        let e = &prj.layout.enclosures[self.enclosure];
        self.in_room = e.is_room();
        let faces = e.faces();
        if !faces.contains(&self.face) {
            self.show_face(faces[0], false);
        }
        if !self.in_room && self.view == View::Plan {
            self.view = View::Front;
        }
        Some(self.enclosure)
    }

    pub fn reset_camera(&mut self) {
        self.cam = None;
    }

    /// Shows another enclosure (a cabinet clicked in its room), fitted into the view.
    fn switch_enclosure(&mut self, ei: usize) {
        if self.enclosure != ei {
            self.enclosure = ei;
            self.fit_pending = true;
            self.cam = None;
        }
    }

    /// Selects a wire and turns the 3D camera towards it (wiring assistant).
    pub fn focus_wire(&mut self, prj: &Project, w: &panel::RoutedWire) {
        let Some(e) = prj.layout.enclosures.get(w.enclosure) else { return };
        if self.enclosure != w.enclosure {
            self.cam = None;
        }
        self.enclosure = w.enclosure;
        self.select_wire(w.key());
        if w.door.0.is_some() || w.door.1.is_some() {
            self.door_open = true;
        }
        let pts = &w.route.points;
        if pts.is_empty() {
            return;
        }
        let n = pts.len() as f32;
        let c = p(pts.iter().map(|q| q.x).sum::<f32>() / n, pts.iter().map(|q| q.y).sum::<f32>() / n);
        let at = e.plate_point(c, 0.0);
        self.aim_camera(prj, w.enclosure, [at[0], e.height - at[1], at[2]]);
    }

    /// Turns a zoomed-in 3D camera to `at` (enclosure coordinates). A new camera, or one
    /// zoomed out as far as the whole view, frames everything shown instead: centred on
    /// `at` its zoom would push the rest of the line-up out of the view.
    fn aim_camera(&mut self, prj: &Project, enclosure: usize, at: [f32; 3]) {
        let shown = self.shown_3d(prj, enclosure);
        let pose = shown.iter().find(|s| s.0 == enclosure).map(|s| s.1).unwrap_or_default();
        let full = default_cam(prj, &shown);
        match &mut self.cam {
            Some(cam) if cam.dist < full.dist => cam.target = pose.apply(at),
            Some(cam) => cam.target = full.target,
            None => self.cam = Some(full),
        }
    }

    /// Selects a panel item and turns the 3D view to it (mounting assistant).
    pub fn focus_item(&mut self, prj: &Project, enclosure: usize, id: u64) {
        let Some(e) = prj.layout.enclosures.get(enclosure) else { return };
        let Some(it) = e.items.iter().find(|i| i.id == id) else { return };
        if self.enclosure != enclosure {
            self.cam = None;
        }
        self.enclosure = enclosure;
        self.face = it.face;
        self.select_item(id);
        let at = if it.face == Face::Door {
            self.door_open = true;
            item_middle(e, it, self.prefs_3d.door_open_angle())
        } else {
            let at = e.plate_point(it.center(), 0.0);
            [at[0], e.height - at[1], at[2]]
        };
        self.aim_camera(prj, enclosure, at);
    }

    /// Shows a placed device (from the schematic): selected on its face of its
    /// cabinet or room, a device on the floor of a room in the floor plan; in the 3D
    /// view with the camera close to it.
    pub fn focus_device(&mut self, prj: &Project, tag: &str, three_d: bool) -> bool {
        let Some((ei, it)) = panel::locate(prj, tag) else { return false };
        let e = &prj.layout.enclosures[ei];
        if self.enclosure != ei {
            self.cam = None;
        }
        self.enclosure = ei;
        self.in_room = e.is_room();
        self.face = it.face;
        self.select_item(it.id);
        self.fit_pending = true;
        if !three_d {
            self.view = if self.in_room && it.face == Face::Bottom { View::Plan } else { View::Front };
            return true;
        }
        self.view = View::ThreeD;
        if it.face == Face::Door {
            self.door_open = true;
        }
        let (lo, hi) = panel::item_box(e, it);
        // On the door where the device is once the door is open.
        let at = item_middle(e, it, self.prefs_3d.door_open_angle());
        let shown = self.shown_3d(prj, ei);
        let pose = shown.iter().find(|s| s.0 == ei).map(|s| s.1).unwrap_or_default();
        let size = (0..3).map(|k| hi[k] - lo[k]).fold(0.0, f32::max);
        let mut cam = view3d::default_cam(prj, &shown);
        cam.target = pose.apply(at);
        cam.dist = (size * 6.0).clamp(600.0, cam.dist.max(600.0));
        self.cam = Some(cam);
        true
    }

    // ------------------------------------------------------------------ navigator

    pub fn navigator(&mut self, ui: &mut egui::Ui, prj: &mut Project, db: &PartsDb) {
        let mut tree = NavTree::default();
        self.track_dragged_part(ui.ctx(), prj, db);
        // An enclosure dragged (or a part only the parts server has) can be dropped here.
        let enclosure_dragged = self.dragged.as_ref().is_some_and(|(_, part, _)| part.as_ref().is_none_or(parts::is_enclosure));
        let tree_max_h = (ui.available_height() * 0.5).max(140.0);
        // Right-clicked or dropped onto outside the rows: the background of the tree.
        let r = ui_kit::card(ui, |ui| {
            ui.scope_builder(egui::UiBuilder::new().sense(Sense::click()), |ui| {
                ui.horizontal_wrapped(|ui| {
                    // Not selectable: a right click on it opens the menu of the tree.
                    ui.add(egui::Label::new(RichText::new(tr("Enclosures and rooms")).strong()).selectable(false));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icons::button(ui, Icon::Wall, tr("New room")).clicked() {
                            tree.new_room = true;
                        }
                        if icons::button(ui, Icon::Plus, tr("New enclosure")).clicked() {
                            tree.new_enclosure = Some(None);
                        }
                    });
                });
                egui::ScrollArea::vertical().id_salt("enclosure_tree_scroll").max_height(tree_max_h).auto_shrink([false, true]).show(ui, |ui| {
                    self.enclosure_tree(ui, prj, &mut tree);
                });
                if enclosure_dragged {
                    Self::part_drop_zone(ui, &mut tree);
                }
            })
            .response
        });
        ui.add_space(6.0);
        let (on, off) = panel::fit::covers(prj, None);
        r.context_menu(|ui| {
            if icons::text_button(ui, Icon::Enclosure, tr("New enclosure…")).on_hover_text(tr("Search the enclosures of the parts database and the catalogs for a new one")).clicked() {
                tree.new_enclosure = Some(None);
                ui.close();
            }
            if icons::text_button(ui, Icon::Wall, tr("New room")).clicked() {
                tree.new_room = true;
                ui.close();
            }
            // The plastic covers of the panels of every enclosure.
            let tip = tr("The plastic covers of all panels of the field grids of every enclosure");
            if on + off > 0 {
                ui.separator();
            }
            if on > 0 && ui.button(tr("Take off all plastic covers")).on_hover_text(tip).clicked() {
                tree.covers = Some(false);
                ui.close();
            }
            if off > 0 && ui.button(tr("Fit all plastic covers")).on_hover_text(tip).clicked() {
                tree.covers = Some(true);
                ui.close();
            }
        });
        if let Some(fitted) = tree.covers {
            let n = panel::fit::set_covers(prj, None, fitted);
            self.status = if fitted { tr_fmt!("{} plastic covers fitted", n) } else { tr_fmt!("{} plastic covers taken off", n) };
        }
        if let Some(d) = crate::dropped::<PartDrag>(&r) {
            tree.dropped = Some((d.number.clone(), None));
        }
        if tree.new_room {
            self.new_room(prj);
        }
        if let Some(room) = tree.new_enclosure {
            self.new_enclosure_dialog_in(prj, db, room);
        }
        if let Some((number, room)) = tree.dropped {
            self.part_dropped(prj, db, &number, room);
        }
        ui_kit::card(ui, |ui| self.navigator_devices(ui, prj, db));
    }

    /// While an enclosure is dragged: the place at the end of the navigator's tree where
    /// it is dropped to make a new enclosure.
    fn part_drop_zone(ui: &mut egui::Ui, tree: &mut NavTree) {
        // As high as its text needs in the width of the pane.
        let width = ui.available_width();
        let font = egui::TextStyle::Small.resolve(ui.style());
        let text = tr("Drop an enclosure here to add it; onto a room to put it in there");
        let galley = ui.painter().layout(text.to_string(), font, Color32::PLACEHOLDER, (width - 12.0).max(40.0));
        let (rect, r) = ui.allocate_exact_size(vec2(width, galley.size().y + 12.0), Sense::hover());
        let hovered = r.dnd_hover_payload::<PartDrag>().is_some();
        let v = ui.visuals();
        let color = if hovered { v.selection.stroke.color } else { v.weak_text_color() };
        if hovered {
            ui.painter().rect_filled(rect, 3.0, v.selection.bg_fill.gamma_multiply(0.4));
        }
        ui.painter().rect_stroke(rect, 3.0, Stroke::new(1.0, color), egui::StrokeKind::Inside);
        ui.painter().galley(rect.center() - galley.size() / 2.0, galley, color);
        if let Some(d) = crate::dropped::<PartDrag>(&r) {
            tree.dropped = Some((d.number.clone(), None));
        }
    }

    /// The buildings, rooms and enclosures of the navigator.
    fn enclosure_tree(&mut self, ui: &mut egui::Ui, prj: &mut Project, tree: &mut NavTree) {
        let mut remove = None;
        // Buildings with their levels (the highest first) and the rooms on them, the
        // rooms with the line-ups standing in them, then the other line-ups; bayed
        // enclosures are indented.
        let lineups = panel::lineups(&prj.layout);
        let room_of = |lu: &Vec<usize>| lu.first().and_then(|&i| panel::room_of(&prj.layout, i));
        let mut rows: Vec<(usize, usize)> = Vec::new();
        let mut headings: Vec<(usize, usize, String, Heading)> = Vec::new();
        let room_rows = |rows: &mut Vec<(usize, usize)>, r: usize, indent: usize| {
            rows.push((indent, r));
            for lu in lineups.iter().filter(|lu| room_of(lu) == Some(r)) {
                rows.extend(lu.iter().enumerate().map(|(k, &i)| (indent + 1 + usize::from(k > 0), i)));
            }
        };
        // The site at the root: the buildings and the rooms outside them.
        let site = has_site(&prj.layout);
        if site {
            headings.push((0, 0, tr("Site").to_string(), Heading::Site));
        }
        let d = usize::from(site);
        for (bi, b) in prj.layout.buildings.iter().enumerate() {
            headings.push((rows.len(), d, tr_fmt!("{}  building", b.name), Heading::Building(bi)));
            for l in b.levels.iter().rev() {
                headings.push((rows.len(), d + 1, tr_fmt!("{}  level, floor at {} m", l.name, format!("{:.2}", l.elevation / 1000.0)), Heading::Level(l.id)));
                for r in panel::buildings::rooms_on(&prj.layout, l.id) {
                    room_rows(&mut rows, r, d + 2);
                }
            }
        }
        for r in panel::rooms(&prj.layout).into_iter().filter(|&r| panel::buildings::building_of(&prj.layout, r).is_none()) {
            room_rows(&mut rows, r, d);
        }
        for lu in lineups.iter().filter(|lu| room_of(lu).is_none() && !lu.first().is_some_and(|&i| prj.layout.enclosures[i].is_room())) {
            rows.extend(lu.iter().enumerate().map(|(k, &i)| (usize::from(k > 0), i)));
        }
        let mut act = None;
        let mut headings = headings.into_iter().peekable();
        for (row, (indent, i)) in rows.into_iter().enumerate() {
            while let Some((_, depth, text, heading)) = headings.next_if(|h| h.0 <= row) {
                act = self.nav_heading(ui, prj, depth, text, heading).or(act);
            }
            let e = &prj.layout.enclosures[i];
            let level = (e.is_room() && panel::buildings::building_of(&prj.layout, i).is_some()).then_some(e.level);
            ui.horizontal(|ui| {
                ui.add_space(14.0 * indent as f32);
                let label = if e.is_room() {
                    tr_fmt!("{}  room {} × {} × {}", e.name, format!("{:.0}", e.width), format!("{:.0}", e.depth), format!("{:.0}", e.height))
                } else {
                    format!("{}  {:.0}×{:.0}×{:.0}", e.name, e.width, e.height, e.depth)
                };
                // The delete button stays visible; a long name is shortened instead.
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let tip = if e.is_room() { tr("Delete room") } else { tr("Delete enclosure") };
                    if icons::button(ui, Icon::Delete, tip).clicked() {
                        remove = Some(i);
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        // Dragged onto another row to move it there, a room onto a level
                        // of a building.
                        let r = ui.add(egui::Button::selectable(i == self.enclosure && !self.site, label.as_str()).truncate()).on_hover_text(label.as_str()).interact(Sense::drag());
                        r.dnd_set_drag_payload(DraggedRow(i));
                        if r.clicked() {
                            if e.is_room() {
                                act = Some(NavAction::Open(i));
                            } else {
                                self.open_cabinet(i);
                            }
                        }
                        // A part dropped onto a room, or onto a cabinet standing in one,
                        // goes into that room.
                        let room = if e.is_room() { Some(i) } else { panel::room_of(&prj.layout, i) };
                        if r.dnd_hover_payload::<PartDrag>().is_some() {
                            drop_highlight(ui, r.rect);
                        }
                        if let Some(d) = crate::dropped::<PartDrag>(&r) {
                            tree.dropped = Some((d.number.clone(), room));
                        }
                        // A room goes only among the rooms: onto a room or a cabinet in one.
                        let fits = |d: &DraggedRow| d.0 != i && prj.layout.enclosures.get(d.0).is_some_and(|f| !f.is_room() || room.is_some());
                        if r.dnd_hover_payload::<DraggedRow>().is_some_and(|d| fits(&d)) {
                            let after = drop_line(ui, r.rect);
                            if let Some(d) = crate::dropped::<DraggedRow>(&r) {
                                act = Some(NavAction::Move(d.0, i, after));
                            }
                        }
                        r.context_menu(|ui| {
                            let (text, tip) = if e.is_room() {
                                (tr("New enclosure in this room…"), tr("A new enclosure standing in this room"))
                            } else {
                                (tr("New enclosure…"), tr("Search the enclosures of the parts database and the catalogs for a new one"))
                            };
                            if icons::text_button(ui, Icon::Enclosure, text).on_hover_text(tip).clicked() {
                                tree.new_enclosure = Some(room);
                                ui.close();
                            }
                            let Some(l) = level else { return };
                            if icons::text_button(ui, Icon::Wall, tr("New room on this level")).clicked() {
                                act = Some(NavAction::NewRoomOn(l));
                                ui.close();
                            }
                            if icons::text_button(ui, Icon::Close, tr("Take out of the building")).on_hover_text(tr("Take the room out of the building; it stays where it stands")).clicked() {
                                act = Some(NavAction::TakeOut(i));
                                ui.close();
                            }
                        });
                    });
                });
            });
        }
        for (_, depth, text, heading) in headings {
            act = self.nav_heading(ui, prj, depth, text, heading).or(act);
        }
        Self::room_drag_label(ui, prj);
        if let Some(a) = act {
            self.nav_action(prj, a);
        }
        if let Some(i) = remove {
            // Asked first when something would go with it.
            let e = &prj.layout.enclosures[i];
            let content = !e.items.is_empty() || !e.inner_walls.is_empty() || (e.is_room() && !panel::cabinets_in(&prj.layout, i).is_empty());
            if content {
                self.confirm_remove = Some(i);
            } else {
                self.remove_enclosure(prj, i);
            }
        }
        self.confirm_remove_ui(ui.ctx(), prj);
    }

    /// The devices of the navigator: those to place and those placed in the current
    /// enclosure.
    fn navigator_devices(&mut self, ui: &mut egui::Ui, prj: &Project, db: &PartsDb) {
        if prj.layout.enclosures.is_empty() {
            ui.weak(tr("No enclosure yet – create one with New enclosure, or a room for cabinets with New room."));
            return;
        }
        ui.separator();
        ui.heading(tr("Devices to place"));
        ui.add(egui::TextEdit::singleline(&mut self.device_filter).hint_text(tr("Filter…")));
        let todo = panel::devices_to_place(prj);
        let f = self.device_filter.to_lowercase();
        egui::ScrollArea::vertical().id_salt("todo").max_height(ui.available_height() * 0.5).auto_shrink([false, true]).show(ui, |ui| {
            for d in todo.iter().filter(|d| f.is_empty() || d.tag.to_lowercase().contains(&f)) {
                let active = self.tool == Tool::PlaceDevice(d.tag.clone());
                let text = format!("{}   {:.0}×{:.0}×{:.0}", d.tag, d.w, d.h, d.d);
                let clicked = ui
                    .horizontal(|ui| {
                        let r = ui.selectable_label(active, text).on_hover_text(&d.part).clicked();
                        let part = prj.parts.iter().find(|p| p.number == d.part).or_else(|| db.get(&d.part));
                        if part.is_some_and(|p| p.wall_mountable()) {
                            openecraft_ui::part_editor::wall_badge(ui);
                        }
                        if part.is_some_and(|p| p.floor_standing()) {
                            openecraft_ui::part_editor::floor_badge(ui);
                        }
                        r
                    })
                    .inner;
                if clicked {
                    self.set_tool(Tool::PlaceDevice(d.tag.clone()));
                    if self.view == View::ThreeD {
                        self.view = View::Front;
                    }
                }
            }
            if todo.is_empty() {
                // Nothing placed and nothing to place: the devices have no parts with dimensions yet.
                let placed = prj.layout.enclosures.iter().any(|e| e.items.iter().any(|i| i.kind == ItemKind::Device));
                let tagged = prj.pages.iter().any(|pg| pg.symbols.iter().any(|s| !s.tag.is_empty()));
                if placed || !tagged {
                    ui.weak(tr("All devices with mounting data are placed."));
                } else {
                    ui.weak(tr("No device has mounting data yet: assign parts with dimensions to the devices (Properties › Parts)."));
                }
            }
        });
        ui.separator();
        ui.heading(tr("Placed"));
        let Some(ei) = self.enclosure_index(prj) else { return };
        let mut placed: Vec<&PanelItem> = prj.layout.enclosures[ei].items.iter().filter(|i| i.kind == ItemKind::Device).collect();
        placed.sort_by(|a, b| natural_cmp(&a.tag, &b.tag));
        let e = &prj.layout.enclosures[ei];
        egui::ScrollArea::vertical().id_salt("placed").auto_shrink([false, false]).show(ui, |ui| {
            for it in placed {
                let text = match it.face {
                    Face::Plate => it.tag.clone(),
                    Face::Door => tr_fmt!("{}  (door)", it.tag),
                    f => format!("{}  ({})", it.tag, e.face_title(f)),
                };
                if ui.selectable_label(self.selection.contains(&it.id), text).clicked() {
                    self.face = it.face;
                    self.select_item(it.id);
                }
            }
        });
    }

    // ------------------------------------------------------------------ properties

    #[allow(clippy::too_many_lines)]
    pub fn properties(&mut self, ui: &mut egui::Ui, prj: &mut Project, an: &Analysis, db: &PartsDb) {
        let Some(ei) = self.enclosure_index(prj) else { return };
        if let Some(wi) = self.wire_index(an) {
            ui_kit::card(ui, |ui| self.wire_properties(ui, prj, an, wi));
            return;
        }
        if self.selected_route.as_ref().is_some_and(|k| an.routing.item(k).is_some()) {
            ui_kit::card(ui, |ui| self.route_properties(ui, prj, an));
            return;
        }
        let sel: Vec<u64> = self.selection.iter().copied().collect();
        if sel.len() > 1 {
            ui_kit::card(ui, |ui| {
                ui.label(RichText::new(tr_fmt!("{} items selected", sel.len())).strong());
                ui.horizontal_wrapped(|ui| {
                    if icons::text_button(ui, Icon::Rotate, tr("Rotate")).clicked() {
                        rotate(&mut prj.layout.enclosures[ei], &self.selection);
                    }
                    if icons::text_button(ui, Icon::Delete, tr("Delete")).clicked() {
                        panel::remove_items(&mut prj.layout.enclosures[ei], &self.selection.iter().copied().collect::<Vec<_>>());
                        self.selection.clear();
                    }
                });
                self.selection_tools(ui, prj, ei, &sel);
            });
            return;
        }
        if let Some(id) = sel.first().copied() {
            let air = prj.layout.enclosures[ei].item(id).filter(|it| it.kind == ItemKind::Device && it.face == Face::Plate).and_then(|_| {
                let e = &prj.layout.enclosures[ei];
                panel::thermal::device_temperatures(prj, e, &panel::thermal::heat_map(prj, e)).into_iter().find(|t| t.id == id)
            });
            let auto_class = prj.layout.enclosures[ei].item(id).map(|it| panel::item_class(prj, &panel::device_kinds(prj), &PanelItem { class: String::new(), ..it.clone() })).unwrap_or_default();
            let custom = custom_classes(prj);
            let choices = match prj.layout.enclosures[ei].item(id).map(|it| it.kind) {
                Some(k) if k.is_profile() => panel::profile_choices(k, db.summaries().iter().chain(&prj.parts)),
                _ => Vec::new(),
            };
            let mut new_part = None;
            // A panel of the field grid: its plastic cover can be taken off.
            let insert = prj.layout.enclosures[ei].item(id).is_some_and(|it| panel::fit::is_insert(prj, it));
            let e = &mut prj.layout.enclosures[ei];
            let Some(idx) = e.items.iter().position(|i| i.id == id) else {
                self.selection.clear();
                return;
            };
            let mut it = e.items[idx].clone();
            let before_item = it.clone();
            // A variant resolved along its bases (roadmap 2.22).
            let find = |n: &str| prj.parts.iter().chain(parts::catalog()).find(|p| p.number == n);
            let part = find(&it.part).map(|p| parts::variant::resolve(p, &find).into_owned());
            let (face_w, face_h) = e.face_size(it.face);
            let room_wall = e.is_room() && matches!(it.face, Face::Wall(_) | Face::Inner(..));
            let room_height = e.height;
            // A door or window of a room: no part, class, anchors or turning.
            let opening = room_wall && it.kind == ItemKind::Cutout;
            // Doors and windows of a room are openings, not cutouts of a plate.
            let title = if room_wall && it.kind == ItemKind::Cutout { it.opening.title() } else { it.kind.title() };
            ui.label(RichText::new(title).strong());
            if it.kind == ItemKind::Accessory {
                if let Some(p) = &part {
                    ui.weak(&p.description);
                }
            }
            egui::Grid::new("pitem").num_columns(2).spacing([10.0, 5.0]).show(ui, |ui| {
                if it.kind == ItemKind::Device {
                    ui.label(tr("Device"));
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&it.tag).monospace().strong());
                        if ui.small_button(tr("Show in schematic")).clicked() {
                            self.goto_schematic = Some(it.tag.clone());
                        }
                    });
                    ui.end_row();
                }
                if opening {
                    ui.label(tr("From the left end"));
                    ui.add(egui::DragValue::new(&mut it.x).speed(1.0).suffix(" mm")).on_hover_text(tr("Distance of the opening from the left end of the wall, seen from inside the room"));
                    ui.end_row();
                } else {
                    ui.label(tr("Part"));
                    if it.kind.is_profile() {
                        new_part = profile_part_combo(ui, "itempart", &choices, &it.part);
                    } else {
                        ui.label(RichText::new(if it.part.is_empty() { "–" } else { &it.part }).monospace());
                    }
                    ui.end_row();
                    ui.label("X / Y");
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut it.x).speed(1.0).suffix(" mm"));
                        ui.add(egui::DragValue::new(&mut it.y).speed(1.0).suffix(" mm"));
                    });
                    ui.end_row();
                }
                if insert {
                    ui.label(tr("Plastic cover"));
                    let mut covered = !it.uncovered;
                    if ui.checkbox(&mut covered, tr("Fitted")).on_hover_text(tr("The plastic cover of the panel; without it the frame, the rails and the wiring behind it are seen")).changed() {
                        it.uncovered = !covered;
                    }
                    ui.end_row();
                }
                if matches!(it.kind, ItemKind::Device | ItemKind::Accessory) {
                    ui.label(tr("Width × height"));
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut it.w).speed(0.5).range(1.0..=5000.0).clamp_existing_to_range(false));
                        ui.add(egui::DragValue::new(&mut it.h).speed(0.5).range(1.0..=5000.0).clamp_existing_to_range(false));
                    });
                    ui.end_row();
                    ui.label(tr("Mounted on"));
                    let before = it.face;
                    // Every face of the cabinet with the sides of its mounting planes; an
                    // accessory only where its part allows it.
                    let faces = part.as_ref().filter(|_| it.kind == ItemKind::Accessory).map(panel::allowed_faces).unwrap_or_else(|| Face::ALL.into_iter().chain(panel::plane_faces(e)).collect());
                    egui::ComboBox::from_id_salt("itemface").selected_text(e.face_title(it.face)).show_ui(ui, |ui| {
                        for f in faces {
                            ui.selectable_value(&mut it.face, f, e.face_title(f));
                        }
                    });
                    if it.face != before {
                        // Keep the position in front view; door devices sit directly on the door.
                        let shift = e.face_offset(it.face) - e.face_offset(before);
                        it.x -= shift.x;
                        it.y -= shift.y;
                        it.z = if it.kind == ItemKind::Accessory { before_item.z.min(0.0) } else { 0.0 };
                        it.anchor = Anchor::default();
                        self.face = it.face;
                        self.door_inside = false;
                    }
                    ui.end_row();
                    ui.label(tr("Depth / mounted at"));
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut it.d).speed(0.5).range(1.0..=2000.0).clamp_existing_to_range(false));
                        ui.add(egui::DragValue::new(&mut it.z).speed(0.5).range(0.0..=2000.0).clamp_existing_to_range(false).prefix("z "));
                    });
                    ui.end_row();
                } else if it.kind == ItemKind::Cutout && room_wall {
                    // Doors and windows of a room.
                    ui.label(tr("Opening"));
                    ui.horizontal(|ui| {
                        for o in Opening::ALL {
                            ui.selectable_value(&mut it.opening, o, o.title());
                        }
                    });
                    ui.end_row();
                    if matches!(it.opening, Opening::Door | Opening::Window) {
                        // Hinges left or right seen from inside, in or out, or sliding.
                        ui.label(tr("Opens"));
                        egui::ComboBox::from_id_salt("swing").selected_text(it.swing.title()).show_ui(ui, |ui| {
                            for s in panel::Swing::ALL {
                                ui.selectable_value(&mut it.swing, s, s.title());
                            }
                        })
                        .response
                        .on_hover_text(tr("How the leaf opens: hinged at its left or right edge (seen from inside the room), into or out of the room, or sliding along the wall"));
                        ui.end_row();
                    }
                    ui.label(tr("Width × height"));
                    let floor = it.y + it.h;
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut it.w).speed(5.0).range(100.0..=20_000.0).clamp_existing_to_range(false));
                        ui.add(egui::DragValue::new(&mut it.h).speed(5.0).range(100.0..=room_height).clamp_existing_to_range(false).suffix(" mm"));
                    });
                    ui.end_row();
                    let mut sill = room_height - floor;
                    if it.opening == Opening::Door {
                        sill = 0.0;
                    } else {
                        ui.label(tr("Above the floor"));
                        ui.add(egui::DragValue::new(&mut sill).speed(5.0).range(0.0..=room_height).clamp_existing_to_range(false).suffix(" mm")).on_hover_text(tr("Height of the sill (bottom edge) above the floor"));
                        ui.end_row();
                    }
                    // Openings keep their bottom edge when they grow; doors stand on the floor.
                    it.y = room_height - sill - it.h;
                } else if it.kind == ItemKind::Cutout {
                    ui.label(tr("Shape"));
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut it.round, false, tr("Rectangular"));
                        ui.selectable_value(&mut it.round, true, tr("Round"));
                    });
                    ui.end_row();
                    if it.round {
                        ui.label(tr("Diameter"));
                        if ui.add(egui::DragValue::new(&mut it.w).speed(0.5).range(1.0..=2000.0).clamp_existing_to_range(false).suffix(" mm")).changed() {
                            it.h = it.w;
                        }
                    } else {
                        ui.label(tr("Width × height"));
                        ui.horizontal(|ui| {
                            ui.add(egui::DragValue::new(&mut it.w).speed(0.5).range(1.0..=5000.0).clamp_existing_to_range(false));
                            ui.add(egui::DragValue::new(&mut it.h).speed(0.5).range(1.0..=5000.0).clamp_existing_to_range(false));
                        });
                    }
                    ui.end_row();
                    if it.round {
                        it.h = it.w;
                    }
                } else {
                    ui.label(tr("Length"));
                    let mut len = it.length();
                    let field = egui::DragValue::new(&mut len).speed(5.0).range(it.min_length()..=5000.0).clamp_existing_to_range(false).suffix(" mm");
                    if ui.add(field.update_while_editing(false)).changed() {
                        it.set_length(len);
                    }
                    ui.end_row();
                    ui.label(tr("Orientation"));
                    ui.label(if it.horizontal() { tr("horizontal") } else { tr("vertical") });
                    ui.end_row();
                    if it.kind == ItemKind::Rail {
                        ui.label(tr("Standoff height"));
                        ui.add(egui::DragValue::new(&mut it.z).speed(1.0).range(0.0..=200.0).clamp_existing_to_range(false).suffix(" mm"))
                            .on_hover_text(tr("Rail raised on standoffs above the plate (devices on it move up)"));
                        ui.end_row();
                    }
                }
                if !opening {
                ui.label(tr("Collision class"));
                ui.horizontal(|ui| {
                    let auto = tr_fmt!("Automatic ({})", panel::class_title(&auto_class));
                    let shown = if it.class.is_empty() { auto.clone() } else { panel::class_title(&it.class) };
                    egui::ComboBox::from_id_salt("itemclass").selected_text(shown).show_ui(ui, |ui| {
                        ui.selectable_value(&mut it.class, String::new(), auto);
                        for (k, _) in panel::CLASSES {
                            ui.selectable_value(&mut it.class, k.to_string(), panel::class_title(k));
                        }
                        for k in &custom {
                            ui.selectable_value(&mut it.class, k.clone(), k.as_str());
                        }
                    });
                    ui.add(egui::TextEdit::singleline(&mut it.class).desired_width(70.0).hint_text(tr("own class")));
                })
                .response
                .on_hover_text(tr("The checks keep the distances between classes and let classes overlap as set in Layout checks"));
                ui.end_row();
                }
                if let Some(t) = &air {
                    ui.label(tr("Air temperature"));
                    let text = match t.limit {
                        Some(l) => tr_fmt!("{} °C (max. {} °C)", format!("{:.0}", t.temperature), format!("{l:.0}")),
                        None => format!("{:.0} °C", t.temperature),
                    };
                    if t.limit.is_some_and(|l| t.temperature > l) {
                        ui.colored_label(crate::style::error(), text);
                    } else {
                        ui.label(text);
                    }
                    ui.end_row();
                }
                if it.kind != ItemKind::Cutout {
                    ui.label(tr("Fastening"));
                    let resolved = Fastening::resolve(&PanelItem { fastening: Fastening::Auto, ..it.clone() }, part.as_ref());
                    let text = |f: Fastening| if f == Fastening::Auto { format!("{} ({})", f.title(), resolved.title()) } else { f.title().to_string() };
                    egui::ComboBox::from_id_salt("fastening").selected_text(text(it.fastening)).show_ui(ui, |ui| {
                        for f in Fastening::choices(it.kind) {
                            ui.selectable_value(&mut it.fastening, f, text(f));
                        }
                    });
                    ui.end_row();
                }
                if let Some(patterns) = part.as_ref().map(|p| &p.mounting_data.patterns).filter(|l| !l.is_empty()) {
                    ui.label(tr("Drilling pattern"));
                    let own = tr("The part's own");
                    let shown = if it.pattern.is_empty() { own.to_string() } else { it.pattern.clone() };
                    egui::ComboBox::from_id_salt("drillpattern").selected_text(shown).show_ui(ui, |ui| {
                        ui.selectable_value(&mut it.pattern, String::new(), own);
                        for dp in patterns {
                            ui.selectable_value(&mut it.pattern, dp.name.clone(), dp.name.as_str());
                        }
                    })
                    .response
                    .on_hover_text(tr("The holes and cutouts the device is fitted with: its part's own or a further pattern of the part (rear connection, turned)"));
                    ui.end_row();
                }
                if !opening {
                    ui.label(tr("Horizontal position"));
                    align_editor(ui, "anchorx", &mut it.anchor.x);
                    ui.end_row();
                    ui.label(tr("Vertical position"));
                    align_editor(ui, "anchory", &mut it.anchor.y);
                    ui.end_row();
                }
                if it.kind == ItemKind::Duct {
                    let limit = prj.layout.duct_fill_limit;
                    match an.duct_fill.iter().find(|f| f.enclosure == ei && f.duct == it.id) {
                        Some(f) => {
                            ui.label(tr("Fill level"));
                            ui.label(RichText::new(tr_fmt!("{} % (limit {} %)", format!("{:.0}", f.percent), format!("{limit:.0}"))).color(fill_color(f.percent, limit)));
                            ui.end_row();
                            ui.label(tr("Wires"));
                            ui.label(f.total_wires.to_string());
                            ui.end_row();
                            ui.label(tr("Fullest stretch"));
                            ui.label(tr_fmt!("{} wires, {} – {} mm", f.wires, format!("{:.0}", f.from), format!("{:.0}", f.to)));
                            ui.end_row();
                        }
                        None => {
                            ui.label(tr("Fill level"));
                            ui.label(tr("no wires"));
                            ui.end_row();
                        }
                    }
                }
            });
            ui.horizontal(|ui| {
                if !opening {
                    let label=it.rotation.map(|r|format!("{}°",r.degrees())).unwrap_or_else(||tr("Infer panel rotation from part dimensions").into());
                    egui::ComboBox::from_id_salt("panel_rotation").selected_text(label).show_ui(ui,|ui| {
                        ui.selectable_value(&mut it.rotation,None,tr("Infer panel rotation from part dimensions"));
                        for degrees in [0,90,180,270] {
                            let target=panel::PanelRotation::from_degrees(degrees).unwrap();
                            if ui.selectable_label(it.rotation==Some(target),format!("{degrees}°")).clicked() {
                                let height=part.as_ref().and_then(|p|p.size()).map(|s|s[1]).unwrap_or(it.h);
                                if panel::item_rotation(&it,height).is_quarter()!=target.is_quarter() {it.rotate();}
                                it.rotation=Some(target);
                            }
                        }
                    });
                }
                if !opening && icons::text_button(ui, Icon::Rotate, tr("Rotate")).on_hover_text("R").clicked() {
                    it.rotate();
                }
                if icons::text_button(ui, Icon::Delete, tr("Delete")).on_hover_text(tr("Del")).clicked() {
                    self.selection.clear();
                }
            });
            // A new anchor places the item; a moved anchored item keeps its anchor
            // with the new distances.
            if it.anchor != before_item.anchor {
                let a = it.anchor;
                a.apply(&mut it, (face_w, face_h));
            } else if !it.anchor.is_free() && (it.x, it.y, it.w, it.h) != (before_item.x, before_item.y, before_item.w, before_item.h) {
                it.anchor = it.anchor.capture(&it, e.face_size(it.face));
            }
            let group = it.group;
            if self.selection.is_empty() {
                e.items.remove(idx);
            } else if it != e.items[idx] {
                e.items[idx] = it;
            }
            if group != 0 {
                let name = e.group(group).map(|g| g.name.clone()).unwrap_or_default();
                ui.horizontal(|ui| {
                    ui.label(tr_fmt!("Assembly: {}", name));
                    if ui.small_button(tr("Select assembly")).clicked() {
                        self.selection = panel::group_members(e, group).into_iter().collect();
                    }
                    if ui.small_button(tr("Ungroup")).clicked() {
                        ungroup(e, &[id]);
                    }
                });
            }
            if let Some(part) = new_part.filter(|_| !self.selection.is_empty()) {
                parts::ensure_in_project(prj, db, &part);
                panel::change_profile(prj, ei, id, &part);
            }
            if !self.selection.is_empty() {
                self.selection_tools(ui, prj, ei, &sel);
                self.passage_tools(ui, prj, ei, id);
                self.schematic_tools(ui, prj, ei, id);
            }
            // Wires at this device
            if let Some(it) = prj.layout.enclosures[ei].items.iter().find(|i| i.id == id) {
                let wires: Vec<_> = an.wiring.iter().filter(|w| w.items.0 == it.id || w.items.1 == it.id).collect();
                if !wires.is_empty() {
                    ui.separator();
                    ui.label(RichText::new(tr("Wires")).strong());
                    let mut clicked = None;
                    egui::Grid::new("pwires").striped(true).num_columns(2).show(ui, |ui| {
                        for w in wires {
                            if ui.selectable_label(false, format!("{} – {}", w.from, w.to)).on_hover_text(tr("Show this wire")).clicked() {
                                clicked = Some(w.key());
                            }
                            ui.label(format!("{:.0} mm", w.length));
                            ui.end_row();
                        }
                    });
                    if let Some(key) = clicked {
                        self.select_wire(key);
                    }
                }
            }
            return;
        }
        if prj.layout.enclosures[ei].is_room() {
            ui_kit::card(ui, |ui| self.room_properties(ui, prj, ei, an));
            return;
        }
        // Enclosure properties
        let weight = match an.weights.get(ei).filter(|_| an.weights.len() == prj.layout.enclosures.len()) {
            Some(w) => w.clone(),
            None => panel::enclosure_weight(prj, &prj.layout.enclosures[ei]),
        };
        let e = &mut prj.layout.enclosures[ei];
        let size_before = (e.width, e.height, e.depth);
        ui.label(RichText::new(tr("Enclosure")).strong());
        egui::Grid::new("penc").num_columns(2).spacing([10.0, 5.0]).show(ui, |ui| {
            ui.label(tr("Location"));
            ui.text_edit_singleline(&mut e.name);
            ui.end_row();
            ui.label(tr("Enclosure system"));
            let current = e.system().map(|s| s.title()).unwrap_or(tr("(none)"));
            let mut choice: Option<String> = None;
            egui::ComboBox::from_id_salt("encsystem").selected_text(current).width(200.0).show_ui(ui, |ui| {
                if ui.selectable_label(e.system().is_none(), tr("(none)")).clicked() {
                    choice = Some(String::new());
                }
                for s in &panel::SYSTEMS {
                    if ui.selectable_label(e.build.system == s.id(), s.title()).clicked() {
                        choice = Some(s.id().to_string());
                    }
                }
            });
            if let Some(id) = choice {
                panel::apply_system(e, &id, None);
            }
            ui.end_row();
            if let Some(s) = e.system() {
                ui.label(tr("Standard size"));
                let now = (e.width, e.height, e.depth);
                let label = |(w, h, d): (f32, f32, f32)| format!("{w:.0} × {h:.0} × {d:.0}");
                let standard = s.data.sizes.contains(&now);
                let mut size = None;
                egui::ComboBox::from_id_salt("encsize").selected_text(if standard { label(now) } else { tr("(custom size)").to_string() }).show_ui(ui, |ui| {
                    for x in s.data.sizes {
                        if ui.selectable_label(*x == now, label(*x)).clicked() {
                            size = Some(*x);
                        }
                    }
                });
                if size.is_some() {
                    let id = s.id();
                    panel::apply_system(e, id, size);
                }
                ui.end_row();
            }
            ui.label(tr("Part"));
            ui.label(RichText::new(if e.part.is_empty() { "–" } else { &e.part }).monospace());
            ui.end_row();
            ui.label(tr("Width × height"));
            let old_width = e.width;
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut e.width).speed(5.0).range(100.0..=5000.0).clamp_existing_to_range(false));
                ui.add(egui::DragValue::new(&mut e.height).speed(5.0).range(100.0..=5000.0).clamp_existing_to_range(false));
            });
            ui.end_row();
            ui.label(tr("Depth"));
            ui.add(egui::DragValue::new(&mut e.depth).speed(5.0).range(60.0..=2000.0).clamp_existing_to_range(false).suffix(" mm"));
            ui.end_row();
            ui.label(tr("Plinth"));
            ui.add(egui::DragValue::new(&mut e.build.plinth).speed(5.0).range(0.0..=300.0).clamp_existing_to_range(false).suffix(" mm")).on_hover_text(tr("Height of the plinth, 0 without plinth"));
            ui.end_row();
            if e.system().is_some_and(|s| s.data.bayable) {
                ui.label(tr("Bayed"));
                ui.horizontal(|ui| {
                    ui.checkbox(&mut e.build.left_open, tr("left")).on_hover_text(tr("Bayed to the neighbouring enclosure: no side panel, a baying kit instead"));
                    ui.checkbox(&mut e.build.right_open, tr("right"));
                });
                ui.end_row();
            }
            ui.label(tr("Gland plate"));
            ui.checkbox(&mut e.build.gland_plate, tr("Bottom with removable gland plate"));
            ui.end_row();
            ui.label(tr("Door clearance"));
            ui.add(egui::DragValue::new(&mut e.door_clearance).speed(1.0).range(0.0..=500.0).clamp_existing_to_range(false).suffix(" mm"))
                .on_hover_text(tr("Space behind the door that devices must keep free (door-mounted devices, handles)"));
            ui.end_row();
            // The leaves keep their shares of a new width.
            panel::doors::fit_width(e, old_width);
            ui.label(tr("Door"));
            let double = e.door_leaves.len() > 1;
            ui.horizontal(|ui| {
                if ui.selectable_label(!double, tr("One leaf")).clicked() && double {
                    panel::doors::split(e, None);
                }
                let tip = tr("Two leaves, each hinged at its outer edge; devices on the door go with the leaf under their middle");
                if ui.selectable_label(double, tr("Double door")).on_hover_text(tip).clicked() && !double {
                    panel::doors::split(e, Some(e.width / 2.0));
                }
            });
            ui.end_row();
            // As the buttons left it: one leaf again has no leaves to show.
            if e.door_leaves.len() > 1 {
                ui.label(tr("Left leaf"));
                let mut left = e.door_leaves[0].w;
                let r = ui.add(egui::DragValue::new(&mut left).speed(5.0).range(50.0..=(e.width - 50.0).max(50.0)).clamp_existing_to_range(false).suffix(" mm"));
                if r.on_hover_text(tr("Width of the left leaf; the right one takes the rest of the front")).changed() && e.door_leaves.len() == 2 {
                    panel::doors::split(e, Some(left));
                }
                ui.end_row();
            } else {
                ui.label(tr("Door hinge"));
                ui.horizontal(|ui| {
                    for (hinge, title) in [(panel::DoorHinge::Left, tr("Left")), (panel::DoorHinge::Right, tr("Right"))] {
                        ui.selectable_value(&mut e.door_hinge, hinge, title);
                    }
                })
                .response
                .on_hover_text(tr("Edge the door is hinged at, seen from the front: the 3D view opens the door there and the door wires run over it"));
                ui.end_row();
            }
            let (pw, ph) = e.plate_size();
            ui.label(tr("Mounting plate"));
            ui.label(format!("{pw:.0} × {ph:.0} mm"));
            ui.end_row();
            ui.label(tr("Total weight"));
            let (own, mounted) = (format!("{:.1}", weight.own), format!("{:.1}", weight.mounted));
            ui.label(format!("{:.1} kg", weight.total())).on_hover_text(tr_fmt!("Enclosure {} kg, mounted parts {} kg", own, mounted));
            ui.end_row();
        });
        if !weight.without_weight.is_empty() {
            ui.weak(tr_fmt!("Counted as 0 kg, no weight: {}", weight.without_weight.join(", ")));
        }
        if !weight.without_part.is_empty() {
            ui.weak(tr_fmt!("Counted as 0 kg, no part: {}", weight.without_part.join(", ")));
        }
        if (e.width, e.height, e.depth) != size_before {
            panel::sync_part(e);
            panel::apply_anchors(e);
        }
        egui::CollapsingHeader::new(tr("Components (assembly)")).id_salt("components").show(ui, |ui| {
            egui::Grid::new("pcomp").striped(true).num_columns(3).show(ui, |ui| {
                for c in panel::components(e) {
                    ui.label(c.role.title());
                    ui.label(RichText::new(if c.part.is_empty() { tr("(included)") } else { &c.part }).monospace());
                    ui.label(if c.count > 1 { format!("{} ×", c.count) } else { String::new() });
                    ui.end_row();
                }
            });
        });
        self.planes_section(ui, prj, ei);
        self.lineup_section(ui, prj, ei);
        self.routing_section(ui, prj, an, ei);
        ui.horizontal(|ui| {
            ui.label(tr("Wire reserve per connection"));
            ui.add(egui::DragValue::new(&mut prj.layout.wire_reserve).speed(5.0).range(0.0..=2000.0).clamp_existing_to_range(false).suffix(" mm"));
        });
        ui.horizontal(|ui| {
            ui.label(tr("Duct fill limit"));
            ui.add(egui::DragValue::new(&mut prj.layout.duct_fill_limit).speed(1.0).range(5.0..=100.0).clamp_existing_to_range(false).suffix(" %"))
                .on_hover_text(tr("The check warns about cable ducts filled above this level"));
        });
        ui.checkbox(&mut prj.layout.ferrules, tr("Wire ends with ferrules")).on_hover_text(tr("Production wire list and bill of materials"));
        ui.add_enabled(prj.layout.ferrules, egui::Checkbox::new(&mut prj.layout.twin_ferrules, tr("Twin ferrules where two wires share a connection point")))
            .on_hover_text(tr("Where neither wire has a termination chosen for it"));
        ui.add_enabled_ui(prj.layout.ferrules, |ui| {
            ui.horizontal(|ui| {
                ui.label(tr("Ferrule colour code"));
                egui::ComboBox::from_id_salt("ferrule_code").selected_text(prj.layout.ferrule_code.title()).show_ui(ui, |ui| {
                    for code in openecraft_core::production::FerruleCode::ALL {
                        ui.selectable_value(&mut prj.layout.ferrule_code, code, code.title());
                    }
                });
            })
            .response
            .on_hover_text(tr("Metric and AWG wires get the smallest ferrule that takes them"));
        });
        ui.checkbox(&mut prj.layout.hardware, tr("Fastening hardware in the bill of materials")).on_hover_text(tr("Screws, nuts, washers and rivet nuts of the fixing points"));
        ui.horizontal(|ui| {
            ui.checkbox(&mut prj.layout.auto_glands, tr("Add cable glands for new cables"))
                .on_hover_text(tr("A cable that leaves an enclosure and finds no free gland gets one of its size: in the roof for a device in the room, in the bottom for the field or a cabinet hanging on the wall"));
            if ui.small_button(tr("Add the missing ones")).on_hover_text(tr("A cable gland for every cable that leaves an enclosure and finds no free gland that takes it")).clicked() {
                let out = openecraft_core::routing3d::glands::add_missing(prj);
                self.status = if out.unplaced.is_empty() {
                    tr_fmt!("{} cable glands added", out.added.len())
                } else {
                    let cables: Vec<&str> = out.unplaced.iter().map(|u| u.cable.as_str()).collect();
                    tr_fmt!("{} cable glands added; no free place for {}: make room or add a cable entry flange", out.added.len(), cables.join(", "))
                };
            }
        });
        climate_section(ui, prj, ei);
        ratings_section(ui, prj, ei);
        temperature_rise_section(ui, prj, ei);
        let findings = self.findings(prj, an, ei);
        checks_section(ui, prj, ei, &findings);
        let e = &prj.layout.enclosures[ei];
        let devices = e.items.iter().filter(|i| i.kind == ItemKind::Device).count();
        let wires: Vec<_> = an.wiring.iter().filter(|w| w.in_enclosure(ei)).collect();
        let total: f32 = wires.iter().map(|w| w.length).sum();
        ui.separator();
        ui.add(egui::Label::new(tr_fmt!("{} devices placed, {} wires routed ({} m)", devices, wires.len(), format!("{:.1}", total / 1000.0))).wrap());
        let problems = panel::problems_of(&findings).len();
        let holes = openecraft_core::production::holes(e, &prj.parts).len();
        let cutouts = e.items.iter().filter(|i| i.kind == ItemKind::Cutout).count();
        ui.add(egui::Label::new(tr_fmt!("Mounting plate: {} holes, {} cutouts", holes, cutouts)).wrap());
        ui.horizontal_wrapped(|ui| {
            if icons::text_button(ui, Icon::Download, tr("NC data (DXF)")).on_hover_text(tr("Plate outline, holes per diameter, cutouts")).clicked() {
                self.export = Some((ei, Face::Plate.into(), NcFormat::Dxf));
            }
            if icons::text_button(ui, Icon::Download, tr("NC data (DWG)")).on_hover_text(tr("Plate outline, holes per diameter, cutouts")).clicked() {
                self.export = Some((ei, Face::Plate.into(), NcFormat::Dwg));
            }
            if icons::text_button(ui, Icon::Download, tr("Drilling list (CSV)")).clicked() {
                self.export = Some((ei, Face::Plate.into(), NcFormat::Csv));
            }
        });
        let door_devices = e.items.iter().filter(|i| i.face == Face::Door && i.kind == ItemKind::Device).count();
        ui.label(tr_fmt!("Door: {} devices, {} cutouts", door_devices, openecraft_core::production::openings(e, &prj.parts, Face::Door).len()));
        let leaves: Vec<panel::Sheet> = openecraft_core::production::sheets(e).into_iter().filter(|s| s.leaf.is_some()).collect();
        if leaves.is_empty() {
            ui.horizontal_wrapped(|ui| {
                if icons::text_button(ui, Icon::Download, tr("Door NC data (DXF)")).clicked() {
                    self.export = Some((ei, Face::Door.into(), NcFormat::Dxf));
                }
                if icons::text_button(ui, Icon::Download, tr("Door NC data (DWG)")).clicked() {
                    self.export = Some((ei, Face::Door.into(), NcFormat::Dwg));
                }
                if icons::text_button(ui, Icon::Download, tr("Door cutouts (CSV)")).clicked() {
                    self.export = Some((ei, Face::Door.into(), NcFormat::Csv));
                }
            });
        }
        // A door of several leaves: each leaf is a sheet of its own.
        for s in leaves {
            let (n, m) = (openecraft_core::production::sheet_holes(e, &prj.parts, s).len(), openecraft_core::production::sheet_openings(e, &prj.parts, s).len());
            ui.label(tr_fmt!("{}: {} holes, {} cutouts", s.title(e), n, m));
            ui.horizontal_wrapped(|ui| {
                if icons::text_button(ui, Icon::Download, tr("NC data (DXF)")).clicked() {
                    self.export = Some((ei, s, NcFormat::Dxf));
                }
                if icons::text_button(ui, Icon::Download, tr("NC data (DWG)")).clicked() {
                    self.export = Some((ei, s, NcFormat::Dwg));
                }
                if icons::text_button(ui, Icon::Download, tr("Drilling list (CSV)")).clicked() {
                    self.export = Some((ei, s, NcFormat::Csv));
                }
            });
        }
        if self.face.is_wall() || matches!(self.face, Face::Plane(..)) {
            // The sheet of the face shown: a wall, or a mounting plane with what is on
            // both of its sides.
            let sheet = panel::Sheet::from(self.face);
            let n = openecraft_core::production::sheet_holes(e, &prj.parts, sheet).len();
            ui.label(tr_fmt!("{}: {} holes, {} cutouts", sheet.title(e), n, openecraft_core::production::sheet_openings(e, &prj.parts, sheet).len()));
            ui.horizontal_wrapped(|ui| {
                if icons::text_button(ui, Icon::Download, tr("NC data of this face (DXF)")).clicked() {
                    self.export = Some((ei, sheet, NcFormat::Dxf));
                }
                if icons::text_button(ui, Icon::Download, tr("NC data of this face (DWG)")).clicked() {
                    self.export = Some((ei, sheet, NcFormat::Dwg));
                }
                if icons::text_button(ui, Icon::Download, tr("Drilling list of this face (CSV)")).clicked() {
                    self.export = Some((ei, sheet, NcFormat::Csv));
                }
            });
        }
        if problems > 0 {
            ui.colored_label(crate::style::error(), tr_fmt!("{} placement problems (red) – see Check", problems));
        }
        if icons::text_button(ui, Icon::Plus, tr("Insert mounting layout page")).clicked() {
            self.add_page = Some(e.id);
        }
    }

    /// Properties of a room: size, place in the plant, the cabinets standing in it and
    /// what its walls and ceiling carry.
    fn room_properties(&mut self, ui: &mut egui::Ui, prj: &mut Project, ei: usize, an: &Analysis) {
        let pose = panel::site_poses(prj)[ei];
        let mut site: Option<Option<SitePlace>> = None;
        // The levels of the buildings ("+B1 › L0") and the one the room is on.
        let levels: Vec<(u64, String, f32)> = prj.layout.buildings.iter().flat_map(|b| b.levels.iter().map(move |l| (l.id, format!("{} › {}", b.name, l.name), l.height))).collect();
        let building = panel::buildings::find_level(&prj.layout, prj.layout.enclosures[ei].level).map(|(bi, _)| panel::buildings::building_pose(&prj.layout.buildings[bi]));
        let mut level: Option<Option<u64>> = None;
        let structures = &mut prj.structures;
        let e = &mut prj.layout.enclosures[ei];
        let size_before = (e.width, e.depth, e.height);
        ui.label(RichText::new(tr("Room")).strong());
        egui::Grid::new("proom").num_columns(2).spacing([10.0, 5.0]).show(ui, |ui| {
            ui.label(tr("Location"));
            ui.text_edit_singleline(&mut e.name);
            ui.end_row();
            // The description of its location identifier ("Kitchen" of +KIT), shown on
            // installation plan pages and kept in the structure management.
            ui.label(tr("Description"));
            let id = openecraft_core::render::installation_plan::room_location(&e.name);
            let aspect = openecraft_core::structure::Aspect::Location;
            let mut text = structures.entry(aspect, &id).map(|x| x.description.clone()).unwrap_or_default();
            let r = ui.add_enabled(!id.is_empty(), egui::TextEdit::singleline(&mut text)).on_hover_text(tr("Description of the location identifier of the room in the structure management"));
            if r.changed() {
                structures.define(aspect, &id, &text);
            }
            ui.end_row();
            ui.label(tr("Width × depth"));
            if e.outline.is_empty() {
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut e.width).speed(10.0).range(500.0..=100_000.0).clamp_existing_to_range(false));
                    ui.add(egui::DragValue::new(&mut e.depth).speed(10.0).range(500.0..=100_000.0).clamp_existing_to_range(false).suffix(" mm"));
                });
            } else {
                ui.label(tr_fmt!("{} × {} mm, {} walls", format!("{:.0}", e.width), format!("{:.0}", e.depth), e.outline.len()))
                    .on_hover_text(tr("Extent of the floor plan; change it by its walls"));
            }
            ui.end_row();
            ui.label(tr("Height"));
            ui.add(egui::DragValue::new(&mut e.height).speed(10.0).range(500.0..=20_000.0).clamp_existing_to_range(false).suffix(" mm"));
            ui.end_row();
            level = Self::level_row(ui, &levels, e);
            ui.label(if building.is_some() { tr("Place in the building") } else { tr("Place in the plant") });
            let current = e.site;
            // Shown where it stands: in the building's floor plan when it is on a level.
            let shown = building.map_or(pose.at, |b| b.local(pose.at));
            let angle = pose.angle - building.map_or(0.0, |b| b.angle);
            let mut place = current.unwrap_or(SitePlace { x: shown[0], z: shown[2], angle: angle.to_degrees() });
            ui.horizontal_wrapped(|ui| {
                let mut by_hand = current.is_some();
                let mut changed = ui.checkbox(&mut by_hand, tr("by hand")).on_hover_text(tr("Otherwise from the plant layout, or next to the other line-ups")).changed();
                ui.add_enabled_ui(by_hand, |ui| {
                    changed |= ui.add(egui::DragValue::new(&mut place.x).speed(10.0).prefix("x ").suffix(" mm")).changed();
                    changed |= ui.add(egui::DragValue::new(&mut place.z).speed(10.0).prefix("z ").suffix(" mm")).changed();
                    changed |= ui.add(egui::DragValue::new(&mut place.angle).speed(1.0).range(-360.0..=360.0).clamp_existing_to_range(false).suffix(" °")).changed();
                });
                if changed {
                    site = Some(by_hand.then_some(place));
                }
            })
            .response
            .on_hover_text(tr("Rear left corner of the room on the floor, as in the 3D view with all enclosures; the cabinets in it move with it"));
            ui.end_row();
        });
        if (e.width, e.depth, e.height) != size_before {
            panel::apply_anchors(e);
        }
        if let Some(place) = site {
            prj.layout.enclosures[ei].site = place;
        }
        if let Some(l) = level {
            if let Err(e) = panel::buildings::set_room_level(prj, ei, l, None) {
                self.status = e;
            }
        }
        ui.separator();
        ui.label(RichText::new(tr("Cabinets in the room")).strong());
        let inside = panel::cabinets_in(&prj.layout, ei);
        for &c in &inside {
            let place = panel::room_place(prj, c).unwrap_or_default();
            let (x, z, angle) = (format!("{:.0}", place.x), format!("{:.0}", place.z), format!("{:.0}", place.angle));
            let label = tr_fmt!("{}  x {} mm, z {} mm, turned {} °", prj.layout.enclosures[c].name, x, z, angle);
            if ui.selectable_label(false, label).on_hover_text(tr("Show this cabinet; its place in the room is in its properties")).clicked() {
                self.enclosure = c;
                self.selection.clear();
                self.fit_pending = true;
                self.cam = None;
            }
        }
        if inside.is_empty() {
            ui.weak(tr("No cabinet stands in this room yet."));
        }
        let mut add = None;
        egui::ComboBox::from_id_salt("roomadd").selected_text(tr("➕ Put a cabinet into the room")).width(220.0).show_ui(ui, |ui| {
            for (i, o) in prj.layout.enclosures.iter().enumerate().filter(|(i, o)| !o.is_room() && !inside.contains(i)) {
                if ui.selectable_label(false, &o.name).clicked() {
                    add = Some(i);
                }
            }
        });
        if let Some(c) = add {
            if let Err(e) = panel::set_room(prj, c, Some(ei), None) {
                self.status = e;
            }
        }
        ui.separator();
        ui.label(RichText::new(tr("Walls and ceiling")).strong());
        ui.horizontal(|ui| {
            if ui.button(tr("Floor plan")).on_hover_text(tr("Drag walls and cabinets in the floor plan of the room")).clicked() {
                self.floor_plan();
            }
            if ui.button(tr("Draw walls")).on_hover_text(tr("Draw the walls of the room anew by clicking their corners")).clicked() {
                self.choose_tool(Tool::Walls);
            }
            if !prj.layout.enclosures[ei].outline.is_empty() && ui.button(tr("Rectangular")).on_hover_text(tr("Back to a rectangle of the room's width and depth")).clicked() {
                prj.layout.enclosures[ei].outline.clear();
            }
        });
        let corners = panel::outline(&prj.layout.enclosures[ei]);
        let mut new_outline = None;
        egui::Grid::new("roomwalls").num_columns(3).striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
            let e = &prj.layout.enclosures[ei];
            let walls = panel::walls(e);
            for f in e.faces() {
                let items: Vec<&PanelItem> = e.items.iter().filter(|i| i.face == f).collect();
                if ui.selectable_label(self.face == f && self.view == View::Front, panel::room_face_title(e, f)).on_hover_text(tr("Show and equip this face")).clicked() {
                    self.front_face(f, false);
                }
                match f {
                    Face::Wall(n) => {
                        let mut length = walls[n as usize].length();
                        let r = ui.add(egui::DragValue::new(&mut length).speed(10.0).range(panel::MIN_WALL..=100_000.0).clamp_existing_to_range(false).suffix(" mm").update_while_editing(false));
                        if r.on_hover_text(tr("Length of the wall; its end moves, the next wall with it")).changed() {
                            match panel::wall_length_set(&corners, n as usize, (length / 10.0).round() * 10.0) {
                                Ok(o) => new_outline = Some(o),
                                Err(e) => self.status = e,
                            }
                        }
                    }
                    _ => {
                        ui.label("");
                    }
                }
                ui.label(face_summary(&items));
                ui.end_row();
            }
        });
        if let Some(o) = new_outline {
            if let Err(e) = panel::set_outline(&mut prj.layout.enclosures[ei], &o) {
                self.status = e;
            }
        }
        self.inner_walls_section(ui, prj, ei);
        ui.weak(tr("Devices on a wall sit on a mounting rail; parts marked for wall mounting go directly on the wall (Layout space › Insert › Wall-mounted part)."));
        let findings = self.findings(prj, an, ei);
        checks_section(ui, prj, ei, &findings);
    }

    /// The level of a building a room is on (rows of the room's properties): the new one
    /// when another is chosen (`None`: out of its building).
    fn level_row(ui: &mut egui::Ui, levels: &[(u64, String, f32)], e: &Enclosure) -> Option<Option<u64>> {
        let mut level = None;
        ui.label(tr("Building"));
        let shown = levels.iter().find(|l| l.0 == e.level).map_or_else(|| tr("none").to_string(), |l| l.1.clone());
        egui::ComboBox::from_id_salt("roomlevel")
            .selected_text(shown)
            .show_ui(ui, |ui| {
                if ui.selectable_label(e.level == 0, tr("none")).clicked() && e.level != 0 {
                    level = Some(None);
                }
                for (id, name, _) in levels {
                    if ui.selectable_label(e.level == *id, name.as_str()).clicked() && e.level != *id {
                        level = Some(Some(*id));
                    }
                }
            })
            .response
            .on_hover_text(tr("The level of a building the room is on (Layout space › Buildings); it moves with the building and its level"));
        ui.end_row();
        if let Some(h) = levels.iter().find(|l| l.0 == e.level).map(|l| l.2).filter(|h| e.height > *h) {
            ui.label("");
            ui.colored_label(crate::style::warning(), tr_fmt!("Higher than its level ({} mm)", format!("{h:.0}")));
            ui.end_row();
        }
        level
    }

    /// Inner walls of a room: length, thickness, removing them.
    fn inner_walls_section(&mut self, ui: &mut egui::Ui, prj: &mut Project, ei: usize) {
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr("Inner walls")).strong());
            if ui.button(tr("Draw inner walls")).on_hover_text(tr("Click the ends of the inner walls in the floor plan")).clicked() {
                self.choose_tool(Tool::InnerWalls);
            }
        });
        let mut change = None;
        let mut remove = None;
        egui::Grid::new("roominner").num_columns(4).striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
            for (k, w) in prj.layout.enclosures[ei].inner_walls.iter().enumerate() {
                if ui.selectable_label(self.plan_inner == Some(w.id), format!("I{}", k + 1)).on_hover_text(tr("Select it in the floor plan")).clicked() {
                    self.plan_inner = Some(w.id);
                    self.floor_plan_on();
                }
                let mut length = (w.b[0] - w.a[0]).abs() + (w.b[1] - w.a[1]).abs();
                let mut thickness = w.thickness;
                let l = ui.add(egui::DragValue::new(&mut length).speed(10.0).range(panel::MIN_WALL..=100_000.0).clamp_existing_to_range(false).suffix(" mm")).on_hover_text(tr("Length; its end moves"));
                let t = ui.add(egui::DragValue::new(&mut thickness).speed(1.0).range(10.0..=1000.0).clamp_existing_to_range(false).suffix(" mm")).on_hover_text(tr("Thickness"));
                if l.changed() || t.changed() {
                    change = Some((w.id, (length / 10.0).round() * 10.0, thickness));
                }
                if icons::button(ui, Icon::Delete, tr("Remove the inner wall with everything on it")).clicked() {
                    remove = Some(w.id);
                }
                ui.end_row();
            }
        });
        if let Some((id, length, thickness)) = change {
            let e = &mut prj.layout.enclosures[ei];
            match panel::moved_inner_wall(e, id, 0.0, Some(length), Some(thickness)) {
                Ok(w) => {
                    if let Some(old) = e.inner_walls.iter_mut().find(|x| x.id == id) {
                        *old = w;
                    }
                }
                Err(msg) => self.status = msg,
            }
        }
        if let Some(id) = remove {
            panel::remove_inner_wall(&mut prj.layout.enclosures[ei], id);
            self.plan_inner = None;
        }
    }

    /// Line-up of an enclosure: the neighbours it is bayed to and the cable passages
    /// the wires take into them.
    fn lineup_section(&mut self, ui: &mut egui::Ui, prj: &mut Project, ei: usize) {
        let (left, right) = panel::neighbours(&prj.layout, ei);
        let name = |prj: &Project, i: Option<usize>| i.map(|i| prj.layout.enclosures[i].name.clone()).unwrap_or_else(|| tr("(none)").to_string());
        let mut bay: Option<Option<usize>> = None;
        let mut site: Option<Option<SitePlace>> = None;
        let mut move_to: Option<Option<usize>> = None;
        let mut add = false;
        egui::CollapsingHeader::new(tr("Line-up and cable passages")).id_salt("lineup").default_open(left.is_some() || right.is_some()).show(ui, |ui| {
            egui::Grid::new("plineup").num_columns(2).spacing([10.0, 5.0]).show(ui, |ui| {
                ui.label(tr("Bayed to the right of"));
                egui::ComboBox::from_id_salt("bayedto")
                    .selected_text(name(prj, left))
                    .show_ui(ui, |ui| {
                        if ui.selectable_label(left.is_none(), tr("(none)")).clicked() {
                            bay = Some(None);
                        }
                        for (i, o) in prj.layout.enclosures.iter().enumerate().filter(|(i, _)| *i != ei) {
                            if ui.selectable_label(left == Some(i), &o.name).clicked() {
                                bay = Some(Some(i));
                            }
                        }
                    })
                    .response
                    .on_hover_text(tr("The enclosure stands with its left side against the right side of the chosen one; wires run between them through cable passages"));
                ui.end_row();
                ui.label(tr("Right neighbour"));
                ui.label(name(prj, right));
                ui.end_row();
                ui.label(tr("Room"));
                let room = panel::room_of(&prj.layout, ei);
                egui::ComboBox::from_id_salt("encroom")
                    .selected_text(name(prj, room))
                    .show_ui(ui, |ui| {
                        if ui.selectable_label(room.is_none(), tr("(none)")).clicked() {
                            move_to = Some(None);
                        }
                        for r in panel::rooms(&prj.layout) {
                            if ui.selectable_label(room == Some(r), &prj.layout.enclosures[r].name).clicked() {
                                move_to = Some(Some(r));
                            }
                        }
                    })
                    .response
                    .on_hover_text(tr("The room the line-up stands in; its place is then measured from the rear left inside corner of the room"));
                ui.end_row();
                ui.label(tr("Place in the room"));
                let first = panel::lineup_of(&prj.layout, ei).first().copied().unwrap_or(ei);
                let current = prj.layout.enclosures[first].site;
                let mut place = current.unwrap_or_else(|| {
                    panel::room_place(prj, ei).unwrap_or_else(|| {
                        let pose = panel::site_poses(prj)[first];
                        SitePlace { x: pose.at[0], z: pose.at[2], angle: pose.angle.to_degrees() }
                    })
                });
                ui.horizontal_wrapped(|ui| {
                    let mut by_hand = current.is_some();
                    let mut changed = ui.checkbox(&mut by_hand, tr("by hand")).on_hover_text(tr("Otherwise from the plant layout, or next to the other line-ups")).changed();
                    ui.add_enabled_ui(by_hand, |ui| {
                        changed |= ui.add(egui::DragValue::new(&mut place.x).speed(10.0).prefix("x ").suffix(" mm")).changed();
                        changed |= ui.add(egui::DragValue::new(&mut place.z).speed(10.0).prefix("z ").suffix(" mm")).changed();
                        changed |= ui
                            .add(egui::DragValue::new(&mut place.angle).speed(1.0).range(-360.0..=360.0).clamp_existing_to_range(false).suffix(" °"))
                            .on_hover_text(tr("Turn about the vertical, counter-clockwise seen from above (90 °: the fronts face to the right)"))
                            .changed();
                    });
                    if changed {
                        site = Some(by_hand.then_some(place));
                    }
                })
                .response
                .on_hover_text(tr("Rear left corner of the line-up on the floor, as in the 3D view with all enclosures"));
                ui.end_row();
            });
            let pos = panel::positions(&prj.layout);
            for (hop, other) in [(left, left), (right.map(|_| ei), right)] {
                let (Some(hop), Some(other)) = (hop, other) else { continue };
                let list = panel::passages(&prj.layout, &pos, hop);
                let cutouts = list.iter().filter(|x| x.cutouts != (None, None)).count();
                let other = &prj.layout.enclosures[other].name;
                if list.is_empty() {
                    ui.colored_label(crate::style::lock(), tr_fmt!("No cable passage to {}: wires to it are not routed", other));
                } else if cutouts == 0 {
                    ui.label(tr_fmt!("Open to {}: wires cross beside the mounting plates", other));
                } else {
                    ui.label(tr_fmt!("{} cable passages to {}", cutouts, other));
                }
            }
            if let Some(r) = right {
                ui.horizontal(|ui| {
                    add = icons::text_button(ui, Icon::Plus, &tr_fmt!("Cable passage to {}", prj.layout.enclosures[r].name)).on_hover_text(tr("Round cutouts facing each other in both side walls")).clicked();
                    ui.add(egui::DragValue::new(&mut self.passage_diameter).speed(1.0).range(10.0..=300.0).clamp_existing_to_range(false).suffix(" mm")).on_hover_text(tr("Diameter"));
                });
            }
        });
        match bay {
            Some(Some(l)) => {
                panel::bay_right_of(prj, ei, l);
            }
            Some(None) => panel::unbay(prj, ei),
            None => {}
        }
        if let Some(place) = site {
            panel::set_site(prj, ei, place);
        }
        if let Some(room) = move_to {
            if let Err(e) = panel::set_room(prj, ei, room, None) {
                self.status = e;
            }
        }
        if add {
            let (y, z) = panel::next_passage_place(&prj.layout, ei);
            match panel::add_passage(prj, ei, y, z, self.passage_diameter).first() {
                Some(&id) if !prj.layout.enclosures[ei].build.right_open => {
                    self.show_face(Face::Right, false);
                    self.select_item(id);
                }
                Some(_) => {}
                None => self.status = tr("Both sides are open: the wires need no cutout").to_string(),
            }
        }
    }

    /// A cutout in a side wall towards a bayed neighbour: whether it is a cable
    /// passage, otherwise the facing cutout to add.
    fn passage_tools(&mut self, ui: &mut egui::Ui, prj: &mut Project, ei: usize, id: u64) {
        let Some(face) = prj.layout.enclosures[ei].item(id).filter(|i| i.kind == ItemKind::Cutout).map(|i| i.face) else { return };
        let (left, right) = panel::neighbours(&prj.layout, ei);
        let (hop, other) = match face {
            Face::Right => (right.map(|_| ei), right),
            Face::Left => (left, left),
            _ => return,
        };
        let (Some(hop), Some(other)) = (hop, other) else { return };
        let pos = panel::positions(&prj.layout);
        let used = panel::passages(&prj.layout, &pos, hop).iter().any(|x| x.cutouts.0 == Some(id) || x.cutouts.1 == Some(id));
        let name = prj.layout.enclosures[other].name.clone();
        ui.separator();
        if used {
            ui.label(tr_fmt!("Cable passage to {}", name));
        } else if ui
            .button(tr_fmt!("Add the facing cutout in {}", name))
            .on_hover_text(tr("A cutout of the same size at the same place in the neighbour's side wall: together they are a cable passage"))
            .clicked()
            && panel::add_facing_cutout(prj, ei, id).is_none()
        {
            self.status = tr_fmt!("The side of {} is open", name);
        }
    }

    /// Tools for the selected items: assemblies, aligning, rails, patterns and macros.
    fn selection_tools(&mut self, ui: &mut egui::Ui, prj: &mut Project, ei: usize, sel: &[u64]) {
        let e = &mut prj.layout.enclosures[ei];
        ui.separator();
        if sel.len() > 1 {
            ui.horizontal(|ui| {
                if ui.button(tr("Group as assembly")).on_hover_text(tr("The items are selected and moved together")).clicked() {
                    let n = e.groups.len() + 1;
                    let id = e.items.iter().map(|i| i.id).chain(e.groups.iter().map(|g| g.id)).max().unwrap_or(0) + 1;
                    ungroup(e, sel);
                    e.groups.push(panel::ItemGroup { id, name: tr_fmt!("Assembly {}", n), source: String::new() });
                    for it in e.items.iter_mut().filter(|i| sel.contains(&i.id)) {
                        it.group = id;
                    }
                }
                if e.items.iter().any(|i| sel.contains(&i.id) && i.group != 0) && ui.button(tr("Ungroup")).clicked() {
                    ungroup(e, sel);
                }
            });
            ui.horizontal_wrapped(|ui| {
                for (to, icon) in panel::AlignTo::ALL.into_iter().zip(["⏮", "↔", "⏭", "⏫", "↕", "⏬"]) {
                    if ui.small_button(icon).on_hover_text(to.title()).clicked() {
                        panel::align(e, sel, to);
                    }
                }
                if ui.small_button("|↔|").on_hover_text(tr("Distribute horizontally")).clicked() {
                    panel::distribute(e, sel, true);
                }
                if ui.small_button("|↕|").on_hover_text(tr("Distribute vertically")).clicked() {
                    panel::distribute(e, sel, false);
                }
            });
            let rail = e.items.iter().find(|i| sel.contains(&i.id) && i.kind == ItemKind::Rail).map(|i| i.id);
            if let Some(rail) = rail {
                ui.horizontal(|ui| {
                    let line_up = ui.button(tr("Line up on the rail")).on_hover_text(tr("The selected devices side by side on the selected rail, from its left end")).clicked();
                    ui.label(tr("Gap"));
                    ui.add(egui::DragValue::new(&mut self.rail_gap).speed(0.5).range(0.0..=100.0).clamp_existing_to_range(false).suffix(" mm"));
                    if line_up && !panel::arrange_on_rail(e, rail, sel, self.rail_gap) {
                        self.status = tr("The devices do not fit onto the rail").to_string();
                    }
                });
            }
        }
        // Patterns and macros of doors and windows of a room make no sense.
        let openings = e.is_room() && e.items.iter().filter(|i| sel.contains(&i.id)).all(|i| i.kind == ItemKind::Cutout);
        if openings {
            return;
        }
        ui.horizontal(|ui| {
            if ui.button(tr("Pattern…")).on_hover_text(tr("Copies in rows and columns")).clicked() {
                self.pattern = Some(PatternDialog { nx: 2, ny: 1, px: 50.0, py: 50.0 });
            }
            if ui.button(tr("Save as 3D macro…")).clicked() {
                self.save_macro = Some(String::new());
            }
        });
    }

    fn wire_properties(&mut self, ui: &mut egui::Ui, prj: &mut Project, an: &Analysis, wi: usize) {
        let w = &an.wiring[wi];
        ui.label(RichText::new(tr("Wire")).strong());
        egui::Grid::new("pwire").num_columns(2).spacing([10.0, 5.0]).show(ui, |ui| {
            ui.label(tr("From"));
            ui.label(RichText::new(&w.from).monospace().color(wire_highlight()));
            ui.end_row();
            ui.label(tr("To"));
            ui.label(RichText::new(&w.to).monospace().color(wire_highlight()));
            ui.end_row();
            ui.label(tr("Potential"));
            ui.label(&w.potential);
            ui.end_row();
            ui.label(tr("Length"));
            ui.label(format!("{:.0} mm", w.length));
            ui.end_row();
            ui.label(tr("Routing"));
            ui.label(w.routing());
            ui.end_row();
            if !w.legs.is_empty() {
                ui.label(tr("Enclosures"));
                ui.label(w.enclosure_names(&prj.layout));
                ui.end_row();
            }
            if let Some(ri) = an.routing.items.iter().position(|i| i.wire == Some(wi)) {
                let it = &an.routing.items[ri];
                ui.label(tr("Bundles"));
                ui.label(tr_fmt!("{} (class {})", an.routing.bundles_of(ri).len(), it.class.title()));
                ui.end_row();
                ui.label(tr("Cut length"));
                ui.label(format!("{:.0} mm", it.cut));
                ui.end_row();
            }
            ui.label(tr("Wire ends"));
            ui.label(format!("{} / {}", end_kind(w.ends.0), end_kind(w.ends.1)))
                .on_hover_text(tr("Where the wire starts and ends: a connection point from the part data, one generated from the function template, or the device centre if no connection point matches"));
            ui.end_row();
            if !w.color.is_empty() || !w.cross_section.is_empty() {
                ui.label(tr("Colour / cross-section"));
                ui.label(format!("{} {}", w.color, w.cross_section));
                ui.end_row();
            }
            if !w.cross_section.is_empty() {
                let diameter = openecraft_core::harness::outer_diameter(&w.cross_section);
                ui.label(tr("Min. bend radius"));
                ui.label(format!("{:.0} mm", prj.layout.routing.bend_radius(openecraft_core::routing3d::RouteKind::Wire, diameter)));
                ui.end_row();
            }
        });
        ui.label(
            RichText::new(tr_fmt!(
                "{} mm on the plate + {} mm reserve; the rest is the way from the connection points to the plate.",
                format!("{:.0}", w.plate_length()),
                format!("{:.0}", prj.layout.wire_reserve)
            ))
            .weak(),
        );
        if let Some(it) = an.routing.items.iter().find(|i| i.wire == Some(wi) && i.routed()).filter(|_| w.door == (None, None)) {
            routing_ui::control_summary(ui, prj, an, it);
        }
        ui.separator();
        self.wire_ends(ui, prj, an, &w.from, &w.to, &w.cross_section);
        ui.separator();
        ui.label(RichText::new(tr("Connected devices")).strong());
        let mut select = None;
        for (ei, id) in [(w.enclosure, w.items.0), (w.last_enclosure(), w.items.1)] {
            if let Some(it) = prj.layout.enclosures.get(ei).and_then(|e| e.item(id)) {
                ui.horizontal(|ui| {
                    if ui.link(RichText::new(&it.tag).monospace()).on_hover_text(tr("Select device")).clicked() {
                        select = Some((ei, id));
                    }
                    if ui.small_button(tr("Show in schematic")).clicked() {
                        self.goto_schematic = Some(it.tag.clone());
                    }
                });
            }
        }
        if let Some((ei, id)) = select {
            self.switch_enclosure(ei);
            self.select_item(id);
        }
    }

    // ------------------------------------------------------------------ dialogs

    /// Whether one of the dialogs of [`PanelUi::dialogs`] is open: closed, they draw and change nothing.
    pub fn dialog_open(&self) -> bool {
        self.pattern.is_some() || self.save_macro.is_some() || self.new_enclosure.is_some()
    }

    pub fn dialogs(&mut self, ctx: &egui::Context, prj: &mut Project, db: &PartsDb) {
        self.pattern_dialog(ctx, prj);
        self.save_macro_dialog(ctx, prj);
        self.new_enclosure_window(ctx, prj, db);
    }

    fn pattern_dialog(&mut self, ctx: &egui::Context, prj: &mut Project) {
        let Some(pd) = &mut self.pattern else { return };
        let mut open = true;
        let mut apply = false;
        egui::Window::new(tr("Pattern")).open(&mut open).resizable(false).collapsible(false).show(ctx, |ui| {
            egui::Grid::new("pattern").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                ui.label(tr("Columns × rows"));
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut pd.nx).range(1..=50).clamp_existing_to_range(false));
                    ui.add(egui::DragValue::new(&mut pd.ny).range(1..=50).clamp_existing_to_range(false));
                });
                ui.end_row();
                ui.label(tr("Pitch X / Y"));
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut pd.px).speed(1.0).suffix(" mm"));
                    ui.add(egui::DragValue::new(&mut pd.py).speed(1.0).suffix(" mm"));
                });
                ui.end_row();
            });
            ui.weak(tr("Devices are not copied: a device is placed once."));
            apply = icons::text_button(ui, Icon::Check, tr("Copy")).clicked();
        });
        if apply {
            let ids: Vec<u64> = self.selection.iter().copied().collect();
            let new = panel::pattern_copy(prj, self.enclosure, &ids, pd.nx, pd.ny, pd.px, pd.py);
            self.status = tr_fmt!("{} copies placed", new.len());
            self.pattern = None;
        } else if !open {
            self.pattern = None;
        }
    }

    fn save_macro_dialog(&mut self, ctx: &egui::Context, prj: &mut Project) {
        let Some(name) = &mut self.save_macro else { return };
        let mut open = true;
        let mut save = false;
        egui::Window::new(tr("Save as 3D macro")).open(&mut open).resizable(false).collapsible(false).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(tr("Name"));
                ui.text_edit_singleline(name);
            });
            ui.weak(tr("Items with an anchor keep it; the others are inserted relative to the click."));
            let placed = panel::placements(prj, name.trim());
            if placed > 0 {
                ui.checkbox(&mut self.save_updates, tr_fmt!("Update its {} placements", placed));
            }
            save = ui.add_enabled_ui(!name.trim().is_empty(), |ui| icons::text_button(ui, Icon::Check, tr("Save"))).inner.clicked();
        });
        if save {
            let ids: Vec<u64> = self.selection.iter().copied().collect();
            let name = name.trim().to_string();
            if let Some(m) = prj.layout.enclosures.get(self.enclosure).and_then(|e| panel::macro_from_items(e, &ids, &name)) {
                self.status = match panel::save_macro(prj, m.clone()) {
                    Ok(()) if self.save_updates && panel::placements(prj, &name) > 0 => {
                        let done = panel::update_placements(prj, &m);
                        tr_fmt!("3D macro {} saved, {} placements updated in {}", name, done.groups, done.enclosures.join(", "))
                    }
                    Ok(()) => tr_fmt!("3D macro {} saved", name),
                    Err(e) => e,
                };
            }
            self.save_macro = None;
        } else if !open {
            self.save_macro = None;
        }
    }

    // ------------------------------------------------------------------ canvas

    /// [`PanelUi::canvas_on`] writing `prj` in place.
    pub fn canvas(&mut self, ui: &mut egui::Ui, prj: &mut Project, an: &Analysis, db: &PartsDb) {
        self.canvas_on(ui, &mut CopyOnWrite::direct(prj), an, db);
    }

    /// The layout view; it writes `prj` only on frames that change it.
    pub fn canvas_on(&mut self, ui: &mut egui::Ui, prj: &mut CopyOnWrite<'_>, an: &Analysis, db: &PartsDb) {
        self.track_dragged_part(ui.ctx(), prj, db);
        if self.site {
            self.site_canvas(ui, prj, an);
            return;
        }
        let Some(ei) = self.enclosure_index(prj) else {
            ui.centered_and_justified(|ui| {
                ui.label(tr("Create an enclosure or a room (Layout space › New enclosure, New room) to start the panel layout."));
            });
            return;
        };
        let what = match self.view {
            View::ThreeD => "3D".to_string(),
            View::Front if self.face == Face::Door && self.door_inside => tr("Door (inside)").to_string(),
            View::Front if self.face == Face::Door => tr("Door (front)").to_string(),
            View::Plan => tr("Floor plan").to_string(),
            View::Front => prj.layout.enclosures[ei].face_title(self.face),
        };
        let title = format!("{}  ·  {}", prj.layout.enclosures[ei].name, what);
        let tip = tr("The enclosure or room shown (its name) and its view: a face, the floor plan or 3D");
        let placing = if let Tool::PlaceDevice(tag) = &self.tool { Some(tag.clone()) } else { None };
        let profile = self.profile_here();
        // The 3D view gets the full height: its title is drawn over it.
        let row = self.view != View::ThreeD || placing.is_some() || profile.is_some();
        if row {
            ui.horizontal(|ui| {
                if let Some(tag) = &placing {
                    ui.label(RichText::new(tr_fmt!("Placing {}", tag)).strong());
                }
                if let Some((kind, part)) = profile {
                    let choices = panel::profile_choices(kind, db.summaries().iter().chain(&prj.parts));
                    if let Some(picked) = profile_part_combo(ui, "profilepart", &choices, &part) {
                        self.choose_profile_part(kind, &picked);
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.weak(&title).on_hover_text(tip);
                });
            });
            ui.separator();
        }
        let top = ui.cursor().min;
        match self.view {
            View::Front => self.front_view(ui, prj, ei, an, db),
            View::ThreeD => self.view_3d(ui, prj, ei, an),
            View::Plan => self.plan_view(ui, prj, ei),
        }
        if !row {
            // Below the row of buttons at the top middle where a narrow view has no
            // room beside it.
            let font = egui::TextStyle::Body.resolve(ui.style());
            let width = ui.painter().layout_no_wrap(title.clone(), font, Color32::WHITE).size().x;
            let size = ui.spacing().interact_size.y;
            let bar = if self.prefs_3d.view_bar { self.view_bar_commands().len() as f32 * (size + 2.0) + 8.0 } else { 0.0 };
            let below = top.x + 16.0 + width > ui.max_rect().center().x - bar / 2.0;
            let y = if below { size + 24.0 } else { 6.0 };
            let at = egui::Rect::from_min_size(top + egui::vec2(8.0, y), egui::vec2(width + 8.0, 20.0));
            let mut over = ui.new_child(egui::UiBuilder::new().max_rect(at).layout(egui::Layout::left_to_right(egui::Align::Center)));
            over.weak(&title).on_hover_text(tip);
        }
    }

    /// Chooses a tool (Layout space tab of the ribbon); drawing tools show the front view,
    /// those of the mounting planes keep the 3D view.
    pub fn choose_tool(&mut self, tool: Tool) {
        if tool != Tool::Select {
            self.site = false;
        }
        if matches!(tool, Tool::Walls | Tool::InnerWalls) {
            self.view = View::Plan;
            self.wall_points.clear();
        } else if matches!(tool, Tool::Opening(_)) {
            // Placed in the floor plan or in the view of a wall.
            if self.view == View::ThreeD || (self.view == View::Front && !matches!(self.face, Face::Wall(_) | Face::Inner(..))) {
                self.view = View::Plan;
            }
        } else if matches!(tool, Tool::Plane(_)) {
            // A mounting plane is placed in the 3D view or on the face shown.
            if self.view != View::ThreeD {
                self.view = View::Front;
            }
        } else if tool != Tool::Select {
            self.view = View::Front;
        }
        if self.tool_allowed(&tool) {
            self.set_tool(tool);
        }
    }

    /// Shows a face in the front view (Layout space › View).
    pub fn front_face(&mut self, face: Face, inside: bool) {
        self.site = false;
        self.view = View::Front;
        self.show_face(face, inside);
    }

    /// Whether a view setting of Layout space › Show is on; `None` for other commands.
    pub fn view_setting(&self, cmd: Cmd) -> Option<bool> {
        Some(match cmd {
            Cmd::LayoutWires => self.show_wires,
            Cmd::LayoutDuctFill => self.show_fill,
            Cmd::LayoutHeat => self.show_heat,
            Cmd::LayoutLineup => self.show_lineup,
            Cmd::LayoutDoorOpen => self.door_open,
            Cmd::LayoutFramesOpen => self.frames_open,
            Cmd::LayoutSite => self.show_site,
            Cmd::LayoutBuilding => self.show_building,
            Cmd::LayoutZones => self.show_zones,
            Cmd::LayoutPaperPlan => self.show_paper,
            Cmd::LayoutOpenWalls => self.open_walls,
            Cmd::LayoutHideFrontWalls => self.hide_front_walls,
            Cmd::LayoutHideCeiling => self.hide_ceiling,
            Cmd::LayoutHidePvModules => self.hide_pv_modules,
            Cmd::LayoutSeeThroughPv => self.see_through_pv,
            Cmd::LayoutOpenDucts => self.open_ducts,
            _ => return None,
        })
    }

    /// Switches a view setting of Layout space › Show; false for other commands.
    pub fn toggle_view_setting(&mut self, cmd: Cmd) -> bool {
        let flag = match cmd {
            Cmd::LayoutLineup => {
                self.toggle_lineup();
                return true;
            }
            Cmd::LayoutSite => {
                self.toggle_site();
                return true;
            }
            Cmd::LayoutBuilding => {
                self.toggle_building();
                return true;
            }
            Cmd::LayoutWires => &mut self.show_wires,
            Cmd::LayoutDuctFill => &mut self.show_fill,
            Cmd::LayoutHeat => &mut self.show_heat,
            Cmd::LayoutDoorOpen => &mut self.door_open,
            Cmd::LayoutFramesOpen => &mut self.frames_open,
            Cmd::LayoutZones => &mut self.show_zones,
            Cmd::LayoutPaperPlan => &mut self.show_paper,
            Cmd::LayoutOpenWalls => &mut self.open_walls,
            Cmd::LayoutHideFrontWalls => &mut self.hide_front_walls,
            Cmd::LayoutHideCeiling => &mut self.hide_ceiling,
            Cmd::LayoutHidePvModules => &mut self.hide_pv_modules,
            Cmd::LayoutSeeThroughPv => &mut self.see_through_pv,
            Cmd::LayoutOpenDucts => &mut self.open_ducts,
            _ => return false,
        };
        *flag = !*flag;
        true
    }

    /// The view settings the button row of the 3D view offers: those of an enclosure, or
    /// those of rooms and buildings.
    pub fn view_bar_commands(&self) -> &'static [Cmd] {
        use Cmd as C;
        if self.in_room || self.site {
            &[C::LayoutWires, C::LayoutOpenDucts, C::LayoutHideFrontWalls, C::LayoutHideCeiling, C::LayoutOpenWalls, C::LayoutZones, C::LayoutHidePvModules, C::LayoutSeeThroughPv, C::LayoutBuilding, C::LayoutSite]
        } else {
            &[C::LayoutDoorOpen, C::LayoutFramesOpen, C::LayoutWires, C::LayoutDuctFill, C::LayoutHeat, C::LayoutOpenDucts, C::LayoutHideFrontWalls, C::LayoutLineup, C::LayoutSite]
        }
    }

    pub fn toggle_lineup(&mut self) {
        self.show_lineup = !self.show_lineup;
        self.cam = None;
    }

    pub fn toggle_site(&mut self) {
        self.show_site = !self.show_site;
        self.cam = None;
    }

    pub fn toggle_building(&mut self) {
        self.show_building = !self.show_building;
        self.cam = None;
    }

    pub fn fit(&mut self) {
        self.fit_pending = true;
        self.cam = None;
    }

    /// The zoom of the 2D views in percent of the real size (none in the 3D view).
    pub fn zoom_percent(&self) -> Option<f32> {
        (self.view != View::ThreeD).then(|| self.zoom / crate::editor::ZOOM_ACTUAL * 100.0)
    }

    /// A resized 2D view (pane splitter, window) keeps what was in its centre there.
    fn keep_centre(&mut self, rect: Rect) {
        let size = rect.size();
        if self.view_size != egui::Vec2::ZERO && size != self.view_size && !self.fit_pending {
            self.offset += (size - self.view_size) / 2.0;
        }
        self.view_size = size;
    }

    /// Removes an enclosure or room; the cabinets standing in a room stay, without one.
    fn remove_enclosure(&mut self, prj: &mut Project, i: usize) {
        if prj.layout.enclosures[i].is_room() {
            for c in panel::cabinets_in(&prj.layout, i) {
                let _ = panel::set_room(prj, c, None, None);
            }
        }
        panel::unbay(prj, i);
        prj.layout.enclosures.remove(i);
        self.selection.clear();
    }

    /// Asks before an enclosure or room with content is removed.
    fn confirm_remove_ui(&mut self, ctx: &egui::Context, prj: &mut Project) {
        let Some(i) = self.confirm_remove.filter(|&i| i < prj.layout.enclosures.len()) else {
            self.confirm_remove = None;
            return;
        };
        let e = &prj.layout.enclosures[i];
        let question = if e.is_room() {
            tr_fmt!("Delete room {} with everything on its walls? The cabinets standing in it stay, without a room.", e.name)
        } else {
            tr_fmt!("Delete enclosure {} with everything placed in it?", e.name)
        };
        let mut answer = None;
        egui::Modal::new(egui::Id::unique("confirm_remove_enclosure")).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.label(question);
            ui.weak(tr("Undo brings it back."));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button(tr("Delete")).clicked() {
                    answer = Some(true);
                }
                if ui.button(tr("Cancel")).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    answer = Some(false);
                }
            });
        });
        if let Some(delete) = answer {
            self.confirm_remove = None;
            if delete {
                self.remove_enclosure(prj, i);
            }
        }
    }

    /// The walls of the enclosure (Layout space › View › Walls); of a room its walls
    /// and the ceiling.
    pub fn walls_menu(&mut self, ui: &mut egui::Ui, prj: &Project) {
        let room = prj.layout.enclosures.get(self.enclosure).filter(|e| e.is_room());
        let faces = room.map(|e| e.faces()).unwrap_or_else(|| Face::WALLS.to_vec());
        for f in faces {
            let title = match room {
                Some(e) => match panel::side(e, f) {
                    Some(w) => format!("{}  ({:.2} m)", panel::room_face_title(e, f), w.length() / 1000.0),
                    None => panel::room_face_title(e, f),
                },
                None => f.title().to_string(),
            };
            if ui.selectable_label(self.face == f && self.view == View::Front, title).clicked() {
                self.front_face(f, false);
                ui.close();
            }
        }
    }

    /// Shows the floor plan of the room (it stays when it is shown).
    fn floor_plan_on(&mut self) {
        if self.view != View::Plan {
            self.floor_plan();
        }
    }

    /// Shows the floor plan of the room (Layout space › View › Floor plan).
    pub fn floor_plan(&mut self) {
        if self.site {
            self.view = View::Plan;
        } else if self.in_room {
            self.view = if self.view == View::Plan { View::Front } else { View::Plan };
            self.fit_pending = true;
            if self.tool != Tool::Walls {
                self.set_tool(Tool::Select);
            }
        }
    }

    /// Adds a room and shows its rear wall.
    /// A new room, on the level selected in the navigator if there is one.
    pub fn new_room(&mut self, prj: &mut Project) {
        match self.add_new_room(prj) {
            Ok(ri) => self.room_added(prj, ri),
            Err(e) => self.status = e,
        }
    }

    /// Adds a new room to `prj` on the level selected in the navigator if it still exists (the write of
    /// [`PanelUi::new_room`]); its index.
    pub fn add_new_room(&self, prj: &mut Project) -> Result<usize, String> {
        let name = panel::free_name(&prj.layout, "+ROOM");
        let level = self.nav_level.filter(|&l| panel::buildings::level_by_id(&prj.layout, l).is_some());
        panel::buildings::add_room(prj, &name, level)
    }

    /// After [`PanelUi::add_new_room`]: room `ri` shown with its rear wall.
    pub fn room_added(&mut self, prj: &Project, ri: usize) {
        self.nav_level = self.nav_level.filter(|&l| panel::buildings::level_by_id(&prj.layout, l).is_some());
        self.enclosure = ri;
        self.in_room = true;
        self.selection.clear();
        self.show_face(Face::Wall(0), false);
        self.view = View::Plan;
        self.fit_pending = true;
        self.cam = None;
        self.status = match self.nav_level.and_then(|l| panel::buildings::level_by_id(&prj.layout, l)) {
            Some(l) => tr_fmt!("Room added on level {}: drag its walls or draw new ones in the floor plan, put cabinets into it in their properties", l.name),
            None => tr("Room added: drag its walls or draw new ones in the floor plan, put cabinets into it in their properties").to_string(),
        };
    }

    /// Carries out what was done with a level or a room in the navigator.
    fn nav_action(&mut self, prj: &mut Project, act: NavAction) {
        let level_name = |prj: &Project, id: u64| panel::buildings::level_by_id(&prj.layout, id).map(|l| l.name.clone()).unwrap_or_default();
        match act {
            NavAction::Level(id) if self.nav_level == Some(id) => {
                self.nav_level = None;
                if self.level_3d() == Some(id) {
                    // Back to all of the plant, the building highlighted.
                    self.site_plan.level = 0;
                    self.cam = None;
                }
            }
            NavAction::Level(id) => {
                self.nav_level = Some(id);
                if self.view == View::ThreeD {
                    self.show_level(prj, id);
                }
            }
            NavAction::NewRoomOn(id) => {
                self.nav_level = Some(id);
                self.new_room(prj);
            }
            NavAction::Put(r, id) => {
                if prj.layout.enclosures.get(r).is_some_and(|e| e.level == id) {
                    return;
                }
                self.status = match panel::buildings::set_room_level(prj, r, Some(id), None) {
                    Ok(()) => tr_fmt!("Room {} now stands on level {}", prj.layout.enclosures[r].name, level_name(prj, id)),
                    Err(e) => e,
                };
            }
            NavAction::Move(from, to, after) => {
                let (current, name) = (prj.layout.enclosures.get(self.enclosure).map(|e| e.id), prj.layout.enclosures[from].name.clone());
                match panel::order::move_in_tree(prj, from, to, after) {
                    Ok(_) => {
                        // The enclosure shown stays the same one.
                        if let Some(i) = current.and_then(|id| prj.layout.enclosures.iter().position(|e| e.id == id)) {
                            self.enclosure = i;
                        }
                        self.status = tr_fmt!("{} moved", name);
                    }
                    Err(e) => self.status = e,
                }
            }
            NavAction::MoveBuilding(from, to, after) => {
                let shown = self.site_plan.building.and_then(|b| prj.layout.buildings.get(b)).map(|b| b.name.clone());
                if let Ok(at) = panel::order::move_building(prj, from, to, after) {
                    self.site_plan.building = shown.and_then(|n| prj.layout.buildings.iter().position(|b| b.name == n));
                    self.status = tr_fmt!("{} moved", prj.layout.buildings[at].name);
                }
            }
            NavAction::TakeOut(r) => {
                self.status = match panel::buildings::set_room_level(prj, r, None, None) {
                    Ok(()) => tr_fmt!("Room {} taken out of the building; it stays where it stands", prj.layout.enclosures[r].name),
                    Err(e) => e,
                };
            }
            NavAction::Open(r) => self.open_room(r),
            NavAction::Site(b) => self.show_site_plan(b),
            NavAction::SiteTool(t) => self.choose_site_tool(t),
            NavAction::NewBuilding => self.new_building = true,
            NavAction::NewLevel(bi, below) => {
                let Some(b) = prj.layout.buildings.get(bi) else { return };
                let elevation = below.then(|| b.levels.first().map_or(0.0, |l| l.elevation) - panel::buildings::LEVEL_HEIGHT);
                self.status = match panel::buildings::add_level(prj, bi, None, elevation, None) {
                    Ok(id) => {
                        self.nav_level = Some(id);
                        tr_fmt!("Level {} added to building {}; new rooms go onto it", level_name(prj, id), prj.layout.buildings[bi].name)
                    }
                    Err(e) => e,
                };
            }
        }
    }

    /// Shows an enclosure or a room of the project, as a click in the navigator does.
    pub fn show_enclosure(&mut self, prj: &Project, i: usize) {
        match prj.layout.enclosures.get(i) {
            Some(e) if e.is_room() => self.open_room(i),
            Some(_) => self.open_cabinet(i),
            None => {}
        }
    }

    /// Shows the site: its site plan, or all of the plant when the 3D view is shown.
    pub fn show_site(&mut self) {
        self.show_site_plan(None);
    }

    /// Shows an enclosure in the view that is shown.
    fn open_cabinet(&mut self, i: usize) {
        self.site = false;
        self.enclosure = i;
        self.in_room = false;
        self.nav_level = None;
        self.selection.clear();
        self.fit_pending = true;
        self.cam = None;
    }

    /// Shows a room: the 3D view stays, any other view becomes its floor plan.
    fn open_room(&mut self, ri: usize) {
        self.site = false;
        self.enclosure = ri;
        self.in_room = true;
        self.nav_level = None;
        self.selection.clear();
        self.fit_pending = true;
        self.cam = None;
        if self.view != View::ThreeD {
            self.view = View::Plan;
            if self.tool != Tool::Walls {
                self.set_tool(Tool::Select);
            }
        }
    }

    /// Shows the rooms of a level side by side at their places in the 3D view, with the
    /// cabinets standing in them; the site plan highlights them.
    fn show_level(&mut self, prj: &Project, id: u64) {
        let Some((bi, _)) = panel::buildings::find_level(&prj.layout, id) else { return };
        self.show_site_plan(Some(bi));
        self.site_plan.level = id;
    }

    /// Building `bi` of `prj` was added for New building of the navigator: shown in the
    /// site plan.
    pub fn building_added(&mut self, prj: &Project, bi: usize) {
        self.show_site_plan(Some(bi));
        self.status = tr_fmt!("Building {} added with a level at ground level", prj.layout.buildings[bi].name);
    }

    /// Shows the site: its site plan, or all of the plant when the 3D view is shown;
    /// building `b` highlighted.
    fn show_site_plan(&mut self, b: Option<usize>) {
        self.site = true;
        self.site_plan = site_plan::SitePlan { building: b, ..Default::default() };
        self.site_tool = SiteTool::Select;
        self.site_points.clear();
        self.site_drag = None;
        self.selection.clear();
        self.cam = None;
        if self.view != View::ThreeD {
            self.view = View::Plan;
        }
        self.set_tool(Tool::Select);
    }

    /// The site plan of the plant in the canvas: zoomed with the wheel, moved by
    /// dragging; a click on a room shows it.
    fn site_canvas(&mut self, ui: &mut egui::Ui, prj: &mut CopyOnWrite<'_>, an: &Analysis) {
        if self.view == View::ThreeD {
            if let Some(ei) = self.enclosure_index(prj) {
                let level = self.level_3d().and_then(|l| panel::buildings::find_level(&prj.layout, l));
                let what = match level {
                    Some((bi, li)) => {
                        let b = &prj.layout.buildings[bi];
                        tr_fmt!("Level {} of building {}", b.levels[li].name, b.name)
                    }
                    None => tr("Site").to_string(),
                };
                ui.horizontal(|ui| {
                    if level.is_some() {
                        ui.weak(tr("The rooms of the level side by side; click the level again for all of the plant"));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.weak(format!("{what}  ·  3D"));
                    });
                });
                ui.separator();
                self.view_3d(ui, prj, ei, an);
                return;
            }
        }
        self.view = View::Plan;
        ui.horizontal(|ui| {
            let hint = match self.site_tool {
                SiteTool::Select => tr("Wheel: zoom · drag: move · click on a room: its floor plan · drag a corner of the plot boundary"),
                SiteTool::Boundary => tr("Click the corners of the plot boundary · click the first one, double-click or Enter: close · Backspace: back · Esc: stop"),
                SiteTool::Reference => tr("Click where the reference point is"),
                SiteTool::Measure => tr("Click two points to measure from one to the other · Esc: stop"),
                SiteTool::Move => tr("Drag a building to move it · R: turn the building under the pointer by 90° · Esc: stop"),
                SiteTool::EarthRod => tr("Click where an earth rod goes, at or round a building · Esc: stop"),
                SiteTool::AirRod => tr("Click where an air-termination rod goes on a roof · Esc: stop"),
                SiteTool::PvArray => tr("Click where the middle of a freestanding PV array goes · Esc: stop"),
            };
            // The hint in the room the title and the edit button leave, cut short there.
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let editing = self.site_tool == SiteTool::Move;
                if ui.add(egui::Button::selectable(editing, tr("Move buildings"))).on_hover_text(tr("Edit mode: drag the buildings to their places in the site plan and turn them; a click on a room no longer opens it")).clicked() {
                    self.choose_site_tool(SiteTool::Move);
                }
                let what = match self.site_plan.building.and_then(|b| prj.layout.buildings.get(b)) {
                    Some(b) => tr_fmt!("Site plan, building {}", b.name),
                    None => tr("Site plan").to_string(),
                };
                ui.weak(format!("{}  ·  {}", tr("Site"), what));
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add(egui::Label::new(RichText::new(hint).weak()).truncate()).on_hover_text(hint);
                });
            });
        });
        ui.separator();
        let (rect, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        // The part of the plant in view stays while the plan is edited, until it is fitted.
        if self.site_plan.extent.is_none() || self.fit_pending {
            self.site_plan.extent = Some(site_plan::extent(prj));
        }
        let gesture = openecraft_ui::nav::read(ui, &resp);
        self.site_plan.pan += gesture.pan;
        if let (true, Some(m)) = (gesture.zooms(), gesture.at) {
            let old = self.site_plan.zoom;
            let zoom = (old * gesture.zoom).clamp(0.2, 200.0);
            // The point under the pointer stays where it is.
            let c = rect.shrink(16.0).center();
            self.site_plan.pan = (m - c) - (m - c - self.site_plan.pan) * (zoom / old);
            self.site_plan.zoom = zoom;
        }
        // Fingers navigating put a dragged corner back and do not use the tools.
        let dragging_corner = if gesture.touch {
            if let Some((_, old)) = self.site_drag.take() {
                prj.write().layout.plot.outline = old;
            }
            false
        } else {
            self.site_tools(ui, rect, &resp, prj)
        };
        if resp.dragged() && !dragging_corner && !gesture.touch {
            self.site_plan.pan += resp.drag_delta();
        }
        if self.fit_pending {
            self.site_plan.zoom = 1.0;
            self.site_plan.pan = Vec2::ZERO;
            self.fit_pending = false;
        }
        let plan = site_plan::SitePlan { earthing: self.selected_earthing, array: self.selected_array, ..self.site_plan };
        let hovered = site_plan::paint(ui, rect, prj, &plan, resp.hover_pos()).filter(|_| self.site_tool == SiteTool::Select && !dragging_corner);
        self.paint_site_tools(ui, rect, prj, resp.hover_pos());
        // An earth electrode or a part of the lightning protection under the pointer:
        // selected by a click (before the room under it).
        if self.site_tool == SiteTool::Select && !dragging_corner {
            let frame = site_plan::frame(rect, prj, &self.site_plan);
            let poses = panel::site_poses(prj);
            if let Some(target) = resp.hover_pos().and_then(|p| site_plan::earthing_at(prj, &poses, &frame, p)) {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                if resp.clicked() {
                    self.select_earthing(prj, target);
                    return;
                }
                return;
            }
            // A freestanding PV array: its properties by a click.
            if let Some(id) = resp.hover_pos().and_then(|p| site_plan::ground_array_at(prj, &frame, p)) {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                if resp.clicked() {
                    self.select_array(prj, id);
                }
                return;
            }
        }
        if let Some(ri) = hovered {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            if resp.clicked() {
                self.open_room(ri);
                return;
            }
            resp.on_hover_text(tr_fmt!("{}: click to show its floor plan", prj.layout.enclosures[ri].name));
        }
    }

    /// A heading of the navigator: a building, or a level (`level`) that is selected for
    /// new rooms by a click, takes rooms dropped onto it and has a context menu.
    fn nav_heading(&self, ui: &mut egui::Ui, prj: &Project, depth: usize, text: String, heading: Heading) -> Option<NavAction> {
        ui.horizontal(|ui| {
            ui.add_space(14.0 * depth as f32);
            let id = match heading {
                Heading::Site => {
                    let r = ui.add(egui::Button::selectable(self.site && self.site_plan.building.is_none(), RichText::new(text).strong()).truncate()).on_hover_text(tr("Click to show the site plan of the buildings, or all of the plant in the 3D view"));
                    let mut act = r.clicked().then_some(NavAction::Site(None));
                    r.context_menu(|ui| {
                        let add = ui.add_enabled_ui(!self.buildings_off, |ui| icons::text_button(ui, Icon::Plus, tr("New building"))).inner;
                        if add.on_hover_text(tr("A building with one level at ground level, beside what stands in the plant")).on_disabled_hover_text(tr("The plugin Buildings is switched off")).clicked() {
                            act = Some(NavAction::NewBuilding);
                            ui.close();
                        }
                        if icons::text_button(ui, Icon::Polygon, tr("Plot boundary")).on_hover_text(tr("Draw the boundary of the plot in the site plan; all buildings have to stay inside it")).clicked() {
                            act = Some(NavAction::SiteTool(SiteTool::Boundary));
                            ui.close();
                        }
                        if icons::text_button(ui, Icon::Pin, tr("Reference point")).on_hover_text(tr("Place the georeferenced point everything is measured from")).clicked() {
                            act = Some(NavAction::SiteTool(SiteTool::Reference));
                            ui.close();
                        }
                    });
                    return act;
                }
                Heading::Building(bi) => {
                    let r = ui.add(egui::Button::selectable(self.site && self.site_plan.building == Some(bi), RichText::new(text).strong()).truncate()).on_hover_text(tr("Click to show the building in the site plan; right-click for new levels")).interact(Sense::drag());
                    r.dnd_set_drag_payload(DraggedBuilding(bi));
                    let mut act = r.clicked().then_some(NavAction::Site(Some(bi)));
                    if r.dnd_hover_payload::<DraggedBuilding>().is_some_and(|d| d.0 != bi) {
                        let after = drop_line(ui, r.rect);
                        if let Some(d) = crate::dropped::<DraggedBuilding>(&r) {
                            act = Some(NavAction::MoveBuilding(d.0, bi, after));
                        }
                    }
                    r.context_menu(|ui| {
                        if icons::text_button(ui, Icon::Plus, tr("Level on top")).on_hover_text(tr("A level on top of the highest one")).clicked() {
                            act = Some(NavAction::NewLevel(bi, false));
                            ui.close();
                        }
                        if icons::text_button(ui, Icon::Plus, tr("Basement")).on_hover_text(tr("A level below the lowest one")).clicked() {
                            act = Some(NavAction::NewLevel(bi, true));
                            ui.close();
                        }
                    });
                    return act;
                }
                Heading::Level(id) => id,
            };
            let r = ui.add(egui::Button::selectable(self.nav_level == Some(id), RichText::new(text).strong()).truncate()).on_hover_text(tr("Click to put new rooms on this level; drop rooms onto it to move them here"));
            let mut act = r.clicked().then_some(NavAction::Level(id));
            r.context_menu(|ui| {
                if icons::text_button(ui, Icon::Wall, tr("New room on this level")).clicked() {
                    act = Some(NavAction::NewRoomOn(id));
                    ui.close();
                }
            });
            // A room of another level.
            let elsewhere = |d: &DraggedRow| prj.layout.enclosures.get(d.0).is_some_and(|e| e.is_room() && e.level != id);
            if r.dnd_hover_payload::<DraggedRow>().is_some_and(|d| elsewhere(&d)) {
                drop_highlight(ui, r.rect);
                if let Some(d) = crate::dropped::<DraggedRow>(&r) {
                    act = Some(NavAction::Put(d.0, id));
                }
            }
            act
        })
        .inner
    }

    /// The label at the pointer while a row is dragged in the navigator.
    fn room_drag_label(ui: &egui::Ui, prj: &Project) {
        let row = egui::DragAndDrop::payload::<DraggedRow>(ui.ctx()).and_then(|d| prj.layout.enclosures.get(d.0)).map(|e| {
            let hint = if e.is_room() { tr("Drop between two rows to move the room there, onto a level to put it on that level") } else { tr("Drop between two rows to move the enclosure there; a bayed one moves within its line-up, or with it") };
            (e.name.clone(), hint)
        });
        let building = egui::DragAndDrop::payload::<DraggedBuilding>(ui.ctx()).and_then(|d| prj.layout.buildings.get(d.0)).map(|b| (b.name.clone(), tr("Drop between two buildings to move it there")));
        let (Some(pos), Some((name, hint))) = (ui.ctx().pointer_latest_pos(), row.or(building)) else { return };
        // Only once the pointer moved away from where the drag began (a click is no drag).
        if !ui.ctx().input(|i| i.pointer.is_decidedly_dragging()) {
            return;
        }
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        egui::Area::new(egui::Id::unique("room_drag_label")).order(egui::Order::Tooltip).fixed_pos(pos + vec2(16.0, 12.0)).interactable(false).show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.label(RichText::new(name).strong());
                ui.weak(hint);
            });
        });
    }

    /// Parts that stand on the floor of a room (pumps, tanks, …) of the parts database,
    /// the project and the catalog, placed on the floor without a device tag.
    pub fn floor_part_menu(&mut self, ui: &mut egui::Ui, prj: &Project, db: &PartsDb) {
        if !self.in_room {
            ui.weak(tr("Choose a room first: floor-standing parts go on its floor."));
            return;
        }
        let mut list: Vec<&parts::Part> = Vec::new();
        for p in db.matching(parts::Part::floor_standing).chain(prj.parts.iter()).chain(parts::catalog()) {
            if p.floor_standing() && !list.iter().any(|x| x.number == p.number) {
                list.push(p);
            }
        }
        list.sort_by(|a, b| a.manufacturer.cmp(&b.manufacturer).then(natural_cmp(&a.number, &b.number)));
        egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
            for p in &list {
                let active = self.tool == Tool::Accessory(p.number.clone()) && self.face == Face::Bottom;
                if ui.selectable_label(active, format!("{} – {}", p.number, p.description)).clicked() {
                    self.front_face(Face::Bottom, false);
                    self.set_tool(Tool::Accessory(p.number.clone()));
                    ui.close();
                }
            }
        });
        if list.is_empty() {
            ui.weak(tr("No parts marked for floor mounting yet. Mark one in the parts management: part editor › Mounting data › Floor mounting."));
            if ui.button(tr("Parts management")).clicked() {
                self.open_parts = true;
                ui.close();
            }
        }
    }

    /// Parts made for direct wall mounting (inverters, charge controllers, …) of the
    /// parts database, the project and the catalog, placed without a device tag.
    pub fn wall_part_menu(&mut self, ui: &mut egui::Ui, prj: &Project, db: &PartsDb) {
        if !self.in_room {
            ui.weak(tr("Choose a room first: wall-mounted parts go on its walls and ceiling."));
            return;
        }
        let mut list: Vec<&parts::Part> = Vec::new();
        for p in db.matching(parts::Part::wall_mountable).chain(prj.parts.iter()).chain(parts::catalog()) {
            if p.wall_mountable() && !list.iter().any(|x| x.number == p.number) {
                list.push(p);
            }
        }
        list.sort_by(|a, b| a.manufacturer.cmp(&b.manufacturer).then(natural_cmp(&a.number, &b.number)));
        egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
            for p in &list {
                let active = self.tool == Tool::Accessory(p.number.clone());
                if ui.selectable_label(active, format!("{} – {}", p.number, p.description)).clicked() {
                    self.view = View::Front;
                    self.set_tool(Tool::Accessory(p.number.clone()));
                    ui.close();
                }
            }
        });
        if list.is_empty() {
            ui.weak(tr("No parts marked for wall mounting yet. Mark one in the parts management: part editor › Mounting data › Wall mounting."));
            if ui.button(tr("Parts management")).clicked() {
                self.open_parts = true;
                ui.close();
            }
        }
    }

    /// Outlets and switches of a room and heating circuit manifolds with their control
    /// boxes, from the parts database, the project, the catalog and the manufacturer
    /// catalogs shipped with OpenECraft: a tab per kind, a search, filters by maker and
    /// type, the list and the part picked with its 3D model and data. Placed, a part of a
    /// shipped catalog comes into the project, then a click on the wall places it at its
    /// mounting height.
    #[allow(clippy::too_many_lines)]
    pub fn installation_menu(&mut self, ui: &mut egui::Ui, prj: &Project, db: &PartsDb) -> Option<MenuWrite> {
        if !self.in_room {
            ui.weak(tr("Choose a room first: outlets, switches and heating circuit manifolds go on its walls."));
            return None;
        }
        // Not justified like the other menus and of a fixed width, so that it does not
        // grow with what it shows.
        let chosen = ui
            .allocate_ui_with_layout(vec2(INSTALLATION_WIDTH, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(INSTALLATION_WIDTH);
                self.breaker_choice(ui, prj);
                self.installation_picker(ui, prj, db)
            })
            .inner;
        let p = chosen?;
        ui.close();
        Some(MenuWrite::Installation(Box::new(p)))
    }

    /// The protective device of the schematic the socket outlets, switches, lights and
    /// heating elements placed go into the schematic for (see
    /// `openecraft_core::installation::into_schematic`), or none.
    fn breaker_choice(&mut self, ui: &mut egui::Ui, prj: &Project) {
        use openecraft_core::installation as inst;
        let breakers = inst::breakers(prj, &openecraft_core::netlist::Netlist::build(prj, true));
        let pick = &mut self.installation;
        if pick.breaker.as_ref().is_none_or(|b| !b.is_empty() && !breakers.iter().any(|x| &x.tag == b)) {
            pick.breaker = Some(breakers.first().map(|b| b.tag.clone()).unwrap_or_default());
        }
        // Buttons, not a list that opens: that would close the menu.
        let tip = tr("Socket outlets, switches, lights and heating elements placed go into the schematic: on the installation page of this protective device, with a cable from the device before it");
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(tr("Protective device")).weak()).on_hover_text(tip);
            for b in &breakers {
                let on = pick.breaker.as_deref() == Some(b.tag.as_str());
                let short = b.tag.rsplit_once('+').map_or(b.tag.as_str(), |(_, t)| t);
                let text = format!("{} {:.0} A", short, b.rated);
                if ui.add(egui::Button::selectable(on, text)).on_hover_text(format!("{}\n{} {:.0} A", b.title(), b.characteristic, b.rated)).clicked() {
                    pick.breaker = Some(b.tag.clone());
                }
            }
            if ui.add(egui::Button::selectable(pick.breaker.as_deref() == Some(""), tr("None: not into the schematic"))).clicked() {
                pick.breaker = Some(String::new());
            }
        });
        ui.separator();
    }

    /// Puts item `id` of part `part`, a socket outlet, switch, light or heating element
    /// just placed, into the schematic for the protective device chosen in the
    /// installation menu; the status tells.
    fn put_into_schematic(&mut self, prj: &mut Project, part: &str, id: u64) {
        use openecraft_core::installation as inst;
        // Data and antenna outlets and smoke alarms have no circuit.
        if !inst::find_part(prj, part).and_then(|p| inst::kind_of(&p)).is_some_and(inst::Kind::mains) {
            self.status = tr("Placed: not connected to the mains, so not into the schematic").to_string();
            return;
        }
        let Some(breaker) = self.installation.breaker.clone().filter(|b| !b.is_empty()) else {
            self.status = tr("Placed, not in the schematic: no protective device chosen (select it and use Put into the schematic)").to_string();
            return;
        };
        self.status = match inst::into_schematic(prj, &breaker, id, &inst::Options::default()) {
            Ok(tag) => match inst::feed_of(prj, &tag) {
                Some((cable, from)) => tr_fmt!("{} is in the schematic: cable {} from {}", tag, cable, from),
                None => tr_fmt!("{} is in the schematic", tag),
            },
            Err(e) => tr_fmt!("Placed, not in the schematic: {}", e),
        };
    }

    /// For a socket outlet, switch, light, heating element or box of a room not in the
    /// schematic yet: the protective device to connect it to and the button that puts it
    /// into the schematic (on the installation page of the circuit, with its cable).
    fn schematic_tools(&mut self, ui: &mut egui::Ui, prj: &mut Project, ei: usize, id: u64) {
        use openecraft_core::installation as inst;
        let e = &prj.layout.enclosures[ei];
        let Some(it) = e.item(id).filter(|it| e.is_room() && it.tag.is_empty() && it.kind == ItemKind::Accessory) else { return };
        let part = it.part.clone();
        if !inst::find_part(prj, &part).and_then(|p| inst::kind_of(&p)).is_some_and(inst::Kind::mains) {
            return;
        }
        ui.separator();
        ui.label(RichText::new(tr("Not in the schematic")).strong()).on_hover_text(tr("Not connected yet: no device, no cable. Choose the protective device of its circuit."));
        self.breaker_choice(ui, prj);
        let chosen = self.installation.breaker.clone().filter(|b| !b.is_empty());
        if ui.add_enabled(chosen.is_some(), egui::Button::new(tr("Put into the schematic"))).clicked() {
            self.put_into_schematic(prj, &part, id);
        }
    }

    /// Places part `part` (from the installation menu) in room `ri` at point `at` of the
    /// plant clicked in the 3D view, into the schematic like [`Self::put_into_schematic`].
    /// `height`: mm above the floor (`None`: the part's mounting height).
    pub(super) fn place_in_room(&mut self, prj: &mut Project, ri: usize, part: &str, at: [f32; 2], height: Option<f32>) {
        match openecraft_core::installation::place_at(prj, ri, part, at, height) {
            Ok(id) => {
                self.status = tr("Placed").to_string();
                self.put_into_schematic(prj, part, id);
                self.select_item(id);
            }
            Err(e) => self.status = e,
        }
    }

    /// The tabs, filters, list and part of the installation menu; the part chosen.
    #[allow(clippy::too_many_lines)]
    fn installation_picker(&mut self, ui: &mut egui::Ui, prj: &Project, db: &PartsDb) -> Option<parts::Part> {
        let all: Vec<Vec<&parts::Part>> = INSTALLATION
            .iter()
            .map(|(_, _, subgroups)| {
                let mut list: Vec<&parts::Part> = Vec::new();
                for p in db.matching(|p| p.wall_mountable() && subgroups.contains(&p.subgroup.as_str())).chain(prj.parts.iter()).chain(parts::catalog()).chain(bundled_parts()) {
                    if p.wall_mountable() && subgroups.contains(&p.subgroup.as_str()) && !list.iter().any(|x| x.number == p.number) {
                        list.push(p);
                    }
                }
                list.sort_by(|a, b| a.manufacturer.cmp(&b.manufacturer).then(a.subgroup.cmp(&b.subgroup)).then(natural_cmp(&a.number, &b.number)));
                list
            })
            .collect();
        let pick = &mut self.installation;
        pick.tab = pick.tab.min(INSTALLATION.len() - 1);
        let mut chosen: Option<parts::Part> = None;
        // The kinds, with how many parts each has.
        ui.horizontal(|ui| {
            for (k, (title, long, _)) in INSTALLATION.iter().enumerate() {
                let text = format!("{}  ({})", tr(title), all[k].len());
                if ui.add(egui::Button::selectable(pick.tab == k, RichText::new(text).strong())).on_hover_text(tr(long)).clicked() && pick.tab != k {
                    pick.tab = k;
                    pick.subgroup.clear();
                    pick.maker.clear();
                }
            }
        });
        ui.separator();
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut pick.search).hint_text(tr("Search number, description, maker")).desired_width(260.0));
            if !pick.search.is_empty() && icons::button(ui, Icon::Close, tr("Clear the search")).clicked() {
                pick.search.clear();
            }
        });
        let list = &all[pick.tab];
        // Filters: the makers and the types of the kind shown.
        let mut makers: Vec<&str> = list.iter().map(|p| p.manufacturer.as_str()).collect();
        makers.dedup();
        makers.sort_unstable();
        makers.dedup();
        let subgroups: Vec<&str> = INSTALLATION[pick.tab].2.iter().copied().filter(|s| list.iter().any(|p| p.subgroup == *s)).collect();
        let chips = |ui: &mut egui::Ui, label: &str, value: &mut String, options: &[&str]| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(label).weak());
                if ui.add(egui::Button::selectable(value.is_empty(), tr("All"))).clicked() {
                    value.clear();
                }
                for o in options {
                    let shown = if o.is_empty() { tr("Generic").to_string() } else { o.to_string() };
                    if ui.add(egui::Button::selectable(value == o, shown)).clicked() {
                        *value = o.to_string();
                    }
                }
            });
        };
        if makers.len() > 1 {
            chips(ui, tr("Maker"), &mut pick.maker, &makers);
        }
        if subgroups.len() > 1 {
            chips(ui, tr("Type"), &mut pick.subgroup, &subgroups);
        }
        let needle = pick.search.trim().to_lowercase();
        let shown: Vec<&parts::Part> = list
            .iter()
            .copied()
            .filter(|p| pick.maker.is_empty() || p.manufacturer == pick.maker)
            .filter(|p| pick.subgroup.is_empty() || p.subgroup == pick.subgroup)
            .filter(|p| needle.is_empty() || [&p.number, &p.description, &p.manufacturer, &p.subgroup].iter().any(|t| t.to_lowercase().contains(&needle)))
            .collect();
        if !shown.iter().any(|p| p.number == pick.focus) {
            pick.focus = shown.first().map(|p| p.number.clone()).unwrap_or_default();
        }
        ui.separator();
        // The list: as tall as its parts, at least as the part picked beside it, at most
        // more than half the window.
        let row = 22.0 + ui.spacing().item_spacing.y;
        let limit = (ui.ctx().content_rect().height() * 0.55).max(320.0);
        let beside = (pick.part_height - row).max(0.0);
        let height = (shown.len().max(1) as f32 * row).max(beside).min(limit);
        let mut part_height = pick.part_height;
        ui.horizontal_top(|ui| {
            // The list: the number and the description of each part over the whole width
            // the part picked leaves.
            ui.vertical(|ui| {
                ui.set_width(INSTALLATION_LIST);
                egui::ScrollArea::vertical().id_salt("installation_list").min_scrolled_height(height).max_height(height).auto_shrink([false, false]).show(ui, |ui| {
                    if shown.is_empty() {
                        ui.weak(tr("No part matches."));
                    }
                    for p in &shown {
                        let active = self.tool == Tool::Accessory(p.number.clone());
                        let focused = pick.focus == p.number;
                        let text = egui::text::LayoutJob::simple_singleline(format!("{}  ", p.number), egui::FontId::proportional(13.0), ui.visuals().strong_text_color());
                        let mut text = text;
                        text.append(&p.description, 0.0, egui::TextFormat { color: ui.visuals().text_color(), font_id: egui::FontId::proportional(13.0), ..Default::default() });
                        let r = ui.add_sized([ui.available_width(), 22.0], egui::Button::selectable(focused || active, text).truncate());
                        let tip = match p.tech_value("Mounting height") {
                            Some(h) => format!("{}\n{}\n{}", p.number, p.description, tr_fmt!("Mounting height: {}", h.trim())),
                            None => format!("{}\n{}", p.number, p.description),
                        };
                        let r = r.on_hover_text(tip);
                        if r.clicked() {
                            pick.focus = p.number.clone();
                        }
                        if r.double_clicked() {
                            chosen = Some((*p).clone());
                        }
                    }
                });
                ui.weak(tr_fmt!("{} of {} parts · double-click: place", shown.len(), list.len()));
            });
            ui.separator();
            // The part picked: its model (drag to turn it) and its data.
            let shown_part = ui.vertical(|ui| {
                ui.set_width(INSTALLATION_PART);
                let Some(p) = shown.iter().find(|p| p.number == pick.focus) else {
                    ui.weak(tr("Pick a part in the list."));
                    return;
                };
                let size = vec2(INSTALLATION_PART, 140.0);
                match p.model_3d.as_ref() {
                    Some(mesh) => openecraft_ui::part_editor::mesh_preview(ui, mesh, size),
                    None => openecraft_ui::part_editor::model_2d_preview(ui, prj.symbol_cache.front_view(p).as_deref(), size),
                }
                ui.label(RichText::new(p.number.as_str()).strong());
                if !p.manufacturer.is_empty() {
                    ui.weak(format!("{} · {}", p.manufacturer, p.subgroup));
                }
                ui.add(egui::Label::new(p.description.as_str()).wrap());
                ui.weak(format!("{:.0} × {:.0} × {:.0} mm", p.width, p.height, p.depth));
                if let Some(h) = p.tech_value("Mounting height") {
                    ui.label(tr_fmt!("Mounting height: {}", h.trim()));
                }
                ui.add_space(4.0);
                if ui.add(egui::Button::new(RichText::new(tr("Place the part")).strong()).min_size(vec2(INSTALLATION_PART, 26.0))).clicked() {
                    chosen = Some((*p).clone());
                }
            });
            part_height = shown_part.response.rect.height();
        });
        pick.part_height = part_height;
        // Heating: a generic manifold of any number of circuits.
        if INSTALLATION[pick.tab].2.contains(&"Heating circuit manifold") {
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(tr("Circuits of a generic manifold"));
                ui.add(egui::DragValue::new(&mut self.manifold_circuits).range(2..=12).clamp_existing_to_range(false));
                if ui.button(tr("Choose")).clicked() {
                    let number = format!("GEN.HCM-{}", self.manifold_circuits);
                    chosen = parts::catalog().iter().find(|p| p.number == number).cloned();
                }
            });
        }
        chosen
    }

    /// The building the earthing menu and the rod tools work on: the one chosen in the
    /// menu, the one highlighted in the site plan, that of the room shown, the only one.
    pub(super) fn earthing_building(&self, prj: &Project) -> Option<usize> {
        let n = prj.layout.buildings.len();
        self.earthing_target
            .filter(|&b| b < n)
            .or(self.site_plan.building.filter(|&b| b < n))
            .or_else(|| panel::buildings::building_of(&prj.layout, self.enclosure))
            .or((n == 1).then_some(0))
    }

    /// Earthing and lightning protection of a building (Layout space › Site): the
    /// building, its earth electrodes to add (earth rods clicked into the site plan) or
    /// delete, its lightning protection with its class and the air-termination rods
    /// clicked onto its roofs.
    #[allow(clippy::too_many_lines)]
    pub fn earthing_menu(&mut self, ui: &mut egui::Ui, prj: &Project) -> Option<MenuWrite> {
        if prj.layout.buildings.is_empty() {
            ui.weak(tr("No building yet: create one with New building, then put rooms on its levels."));
            return None;
        }
        let target = self.earthing_building(prj);
        ui.set_min_width(360.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(tr("Building")).weak());
            for (bi, b) in prj.layout.buildings.iter().enumerate() {
                if ui.add(egui::Button::selectable(target == Some(bi), b.name.as_str())).clicked() {
                    self.earthing_target = Some(bi);
                }
            }
        });
        let Some(bi) = self.earthing_building(prj) else {
            ui.weak(tr("Choose the building."));
            return None;
        };
        let mut write = None;
        ui.separator();
        ui.label(RichText::new(tr("Earth electrodes")).strong());
        ui.horizontal_wrapped(|ui| {
            for kind in [panel::ElectrodeKind::Foundation, panel::ElectrodeKind::Ring] {
                if icons::text_button(ui, Icon::Plus, tr(kind.title())).clicked() {
                    write = Some(MenuWrite::AddElectrode { building: bi, kind });
                }
            }
            if icons::text_button(ui, Icon::Pin, tr(panel::ElectrodeKind::Rod.title())).on_hover_text(tr("Click where the earth rods go in the site plan")).clicked() {
                self.earthing_target = Some(bi);
                self.choose_site_tool(SiteTool::EarthRod);
                ui.close();
            }
        });
        for (k, e) in prj.layout.buildings[bi].electrodes.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(format!("{}  {}", e.name, tr(e.kind.title())));
                if !e.busbar.is_empty() {
                    ui.weak(e.busbar.as_str());
                }
                if icons::button(ui, Icon::Delete, tr("Delete earth electrode")).clicked() {
                    write = Some(MenuWrite::RemoveElectrode { building: bi, index: k });
                }
            });
        }
        ui.separator();
        let b = &prj.layout.buildings[bi];
        let mut on = b.lightning.is_some();
        if ui.checkbox(&mut on, RichText::new(tr("Lightning protection")).strong()).on_hover_text(tr("Air-termination conductors on the ridges and hips (a mesh on flat roofs), down conductors along the outer walls with test joints, ending on the earth electrodes")).changed() {
            write = Some(MenuWrite::Lightning { building: bi, lightning: on.then(panel::Lightning::default) });
        }
        if let Some(lp) = b.lightning.as_ref() {
            ui.horizontal(|ui| {
                for c in 1..=4u8 {
                    if ui.add(egui::Button::selectable(lp.class == c, tr_fmt!("Class {}", panel::lightning::class_name(c)))).clicked() && lp.class != c {
                        write = Some(MenuWrite::Lightning { building: bi, lightning: Some(panel::Lightning { class: c, ..lp.clone() }) });
                    }
                }
            });
        }
        let rods = b.lightning.as_ref().map_or(0, |lp| lp.rods.len());
        ui.horizontal(|ui| {
            if icons::text_button(ui, Icon::Pin, tr("Air-termination rod")).on_hover_text(tr("Click where the air-termination rods go on the roofs in the site plan")).clicked() {
                self.earthing_target = Some(bi);
                self.choose_site_tool(SiteTool::AirRod);
                ui.close();
            }
            if rods > 0 {
                ui.weak(tr_fmt!("{} air-termination rods", rods));
            }
        });
        let poses = panel::site_poses(prj);
        if let Some(g) = panel::lightning::geometry(prj, &poses, bi) {
            ui.weak(tr_fmt!("{} down conductors with test joints, {} m of conductors", g.count(panel::lightning::LpsKind::Down), format!("{:.1}", (g.length(panel::lightning::LpsKind::AirTermination) + g.length(panel::lightning::LpsKind::Roof) + g.length(panel::lightning::LpsKind::Down)) / 1000.0)));
        }
        ui.separator();
        ui.weak(tr("Their places, sizes and busbars are set in the Buildings pane."));
        write
    }

    /// 19-inch parts (technical data `Rack units`) of the parts database, the project
    /// and the catalog, mounted in the highest free units of the rack shown.
    pub fn rack_part_menu(&mut self, ui: &mut egui::Ui, prj: &Project, db: &PartsDb) -> Option<MenuWrite> {
        let Some(ei) = self.enclosure_index(prj).filter(|&i| panel::is_rack(&prj.layout.enclosures[i])) else {
            ui.weak(tr("Choose a 19-inch rack first: 19-inch parts go on its rails."));
            return None;
        };
        let mut list: Vec<parts::Part> = Vec::new();
        for p in db.iter().chain(prj.parts.iter()).chain(parts::catalog()) {
            if p.tech_value("Rack units").is_some() && !list.iter().any(|x| x.number == p.number) {
                list.push(p.clone());
            }
        }
        list.sort_by(|a, b| a.manufacturer.cmp(&b.manufacturer).then(natural_cmp(&a.number, &b.number)));
        let e = &prj.layout.enclosures[ei];
        let used: u32 = panel::rack::occupied(e).iter().map(|o| o.1).sum();
        let total = panel::rack_units(e);
        ui.weak(tr_fmt!("{} of {} rack units free; a part goes into the highest free units", total.saturating_sub(used), total));
        // From the side of the rack that is shown: its rear, otherwise its front.
        let face = if self.face == Face::Rear && self.view == View::Front { Face::Rear } else { Face::Plate };
        let mut write = None;
        egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
            for p in &list {
                let units = p.tech_value("Rack units").unwrap_or_default().to_string();
                if ui.button(format!("{} U  {} – {}", units, p.number, p.description)).clicked() {
                    write = Some(MenuWrite::MountInRack { rack: ei, number: p.number.clone(), face });
                    ui.close();
                }
            }
        });
        write
    }

    /// Fans, filters, cable glands, lights and handles for the face shown.
    pub fn accessory_menu(&mut self, ui: &mut egui::Ui, prj: &Project, db: &PartsDb) {
        let face = self.face;
        let accessories: Vec<parts::Part> = accessory_parts(db, prj).into_iter().filter(|p| panel::allowed_faces(p).contains(&face)).collect();
        for p in &accessories {
            let active = self.tool == Tool::Accessory(p.number.clone());
            if ui.selectable_label(active, format!("{} – {}", p.subgroup, p.number)).on_hover_text(&p.description).clicked() {
                self.view = View::Front;
                self.set_tool(Tool::Accessory(p.number.clone()));
                ui.close();
            }
        }
        if accessories.is_empty() {
            ui.weak(tr("(no entries)"));
        }
    }

    /// The 3D macros: built-in and the project's own (which can be deleted).
    pub fn macro_menu(&mut self, ui: &mut egui::Ui, prj: &Project) -> Option<MenuWrite> {
        let macros = panel::all_macros(prj);
        let mut remove = None;
        for m in &macros {
            ui.horizontal(|ui| {
                let active = self.tool == Tool::Macro(m.name.clone());
                let text = if m.is_builtin() { m.title().to_string() } else { format!("★ {}", m.name) };
                if ui.selectable_label(active, text).on_hover_text(&m.description).clicked() {
                    self.view = View::Front;
                    self.set_tool(Tool::Macro(m.name.clone()));
                    ui.close();
                }
                if !m.is_builtin() && prj.shadowed("macro", &m.name).is_none() && openecraft_ui::icons::button(ui, openecraft_ui::icons::Icon::Delete, tr("Delete macro")).clicked() {
                    remove = Some(m.name.clone());
                }
            });
        }
        remove.map(MenuWrite::RemoveMacro)
    }

    /// Shows a face in the front view.
    fn show_face(&mut self, face: Face, inside: bool) {
        if self.face != face {
            self.selection.clear();
            self.selected_wire = None;
            self.fit_pending = true;
        }
        self.face = face;
        self.door_inside = inside;
        if !self.tool_allowed(&self.tool) {
            self.set_tool(Tool::Select);
        }
    }

    /// Mirror axis of the inside view of the door: face x ↔ `width - x`.
    fn mirror(&self, e: &Enclosure) -> Option<f32> {
        (self.face == Face::Door && self.door_inside).then_some(e.width)
    }

    fn s2w(&self, rect: Rect, s: Pos2) -> P {
        p((s.x - rect.min.x - self.offset.x) / self.zoom, (s.y - rect.min.y - self.offset.y) / self.zoom)
    }

    #[allow(clippy::too_many_lines)]
    fn front_view(&mut self, ui: &mut egui::Ui, prj: &mut CopyOnWrite<'_>, ei: usize, an: &Analysis, db: &PartsDb) {
        let pal = Palette::new(ui.visuals().dark_mode);
        let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        crate::editor::take_keys(ui, &resp);
        let rect = resp.rect;
        self.keep_centre(rect);
        let (ew, eh) = prj.layout.enclosures[ei].view_size(self.face);
        if self.fit_pending && rect.width() > 100.0 && rect.height() > 100.0 {
            self.zoom = ((rect.width() - 40.0) / ew).min((rect.height() - 40.0) / eh).max(0.05);
            self.offset = vec2((rect.width() - ew * self.zoom) / 2.0, (rect.height() - eh * self.zoom) / 2.0);
            self.fit_pending = false;
        }
        // Zoom / pan
        let gesture = openecraft_ui::nav::read(ui, &resp);
        self.offset += gesture.pan;
        if let (true, Some(at)) = (gesture.zooms(), gesture.at) {
            let before = self.s2w(rect, at);
            self.zoom = (self.zoom * gesture.zoom).clamp(0.05, 20.0);
            self.offset = at - rect.min - vec2(before.x, before.y) * self.zoom;
        }
        // While something is moved only the middle button pans: the others rotate or move.
        let mods = ui.input(|i| i.modifiers);
        let gestures = crate::gestures::get(ui.ctx());
        let panning = gestures.dragged(MouseAction::PanView, &resp, mods) && (self.drag.is_none() || resp.dragged_by(PointerButton::Middle));
        if panning {
            self.offset += resp.drag_delta();
        }
        let navigating = gesture.touch || (panning && resp.dragged_by(PointerButton::Primary));
        // Fingers navigating end a move of the first one where it is.
        if gesture.touch {
            if let Some(drag) = self.drag.take() {
                let moved: Vec<u64> = drag.originals.iter().map(|o| o.0).collect();
                panel::capture_anchors(&mut prj.write().layout.enclosures[ei], &moved);
            }
        }
        let ptr = ui.input(|i| i.pointer.hover_pos()).filter(|q| rect.contains(*q));
        // Plate coordinates of the pointer
        let fm = prj.layout.enclosures[ei].face_offset(self.face);
        let mirror = self.mirror(&prj.layout.enclosures[ei]);
        let unmirror = move |q: P| p(mirror.map(|m| m - q.x).unwrap_or(q.x), q.y);
        let plate = ptr.map(|s| unmirror(self.s2w(rect, s)) - fm);
        let snapped = plate.map(|q| p(panel::snap(q.x), panel::snap(q.y)));

        self.update_text_fields(prj, ei);
        let text_on = self.text_mode();
        // Keyboard (in text mode its own)
        if self.keys_active && !ui.ctx().egui_wants_keyboard_input() && !text_on {
            let sc = crate::shortcuts::get(ui.ctx());
            let (esc, del, r, f) = ui.input(|i| (i.key_pressed(Key::Escape), sc.cmd_pressed(i, Cmd::Delete), sc.cmd_pressed(i, Cmd::Rotate), sc.cmd_pressed(i, Cmd::FitPage)));
            for ev in ui.input(|i| i.events.clone()) {
                match ev {
                    egui::Event::Copy if !self.selection.is_empty() => self.copy_selection(ui.ctx(), prj),
                    egui::Event::Cut if !self.selection.is_empty() => self.cut_selection(ui.ctx(), prj.write()),
                    egui::Event::Paste(text) => {
                        if let Some(clip) = panel::PanelClip::from_text(&text).filter(|c| !c.is_empty()) {
                            self.clip = Some(clip);
                            self.paste();
                        }
                    }
                    _ => {}
                }
            }
            if del && !self.selection.is_empty() {
                self.remove_selection(prj.write(), ei);
            }
            // Esc closes an open context menu only.
            if esc && !egui::Popup::is_any_open(ui.ctx()) {
                if self.start.is_some() || !self.path_points.is_empty() {
                    self.start = None;
                    self.path_points.clear();
                } else if self.tool != Tool::Select {
                    self.set_tool(Tool::Select);
                } else {
                    self.deselect();
                }
            }
            if !self.tool_allowed(&self.tool) {
                self.set_tool(Tool::Select);
            }
            if r && !self.selection.is_empty() {
                rotate(&mut prj.write().layout.enclosures[ei], &self.selection);
            }
            if f {
                self.fit_pending = true;
            }
        }
        let moving_primary = self.drag.is_some() && ui.input(|i| i.pointer.button_down(PointerButton::Primary));
        // The context menu of the selection (a right click ends the other tools, it
        // turns items being moved).
        let menu = self.tool == Tool::Select && !moving_primary && !gesture.touch;

        // Mouse (not while fingers or the left button navigate)
        let finish = gestures.double_clicked(MouseAction::FinishByDoubleClick, &resp, mods);
        let sc = crate::shortcuts::get(ui.ctx());
        let enter = !ui.ctx().egui_wants_keyboard_input() && ui.input(|i| sc.action_pressed(i, Action::FinishPolyline));
        self.control_feedback(an);
        if self.tool == Tool::Select && self.double_click_other && gestures.double_clicked(MouseAction::OpenProperties, &resp, mods) && !self.pick().is_empty() {
            self.show_schematic = true;
        }
        match self.tool.clone() {
            _ if navigating => {}
            Tool::Select if text_on => {
                let kb = self.keys_active && !ui.ctx().egui_wants_keyboard_input();
                self.text_input(ui, &resp, prj, ei, rect, kb);
            }
            Tool::Select if self.grips_2d(ui, &resp, prj, ei, rect) => {}
            Tool::Select if self.control_points_2d(ui, &resp, prj, ei, rect, an) => {}
            Tool::Select => self.select_and_move(ui, &resp, prj, ei, rect, an),
            Tool::Rail | Tool::Duct | Tool::Busbar => {
                if let (true, Some(sn)) = (resp.clicked_by(PointerButton::Primary), snapped) {
                    match self.start.take() {
                        None => self.start = Some(sn),
                        Some(a) if !a.same(sn) => {
                            let prj = prj.write();
                            let (kind, part) = self.profile_here().unwrap_or((ItemKind::Duct, panel::DUCT_PART.into()));
                            parts::ensure_in_project(prj, db, &part);
                            if kind == ItemKind::Busbar {
                                parts::ensure_in_project(prj, db, openecraft_core::production::BUSBAR_HOLDER);
                            }
                            let item = PanelItem { face: self.face, ..panel::new_profile(prj, kind, &part, a, sn) };
                            prj.layout.enclosures[ei].items.push(item);
                        }
                        Some(_) => {}
                    }
                }
            }
            Tool::Cutout => {
                if let (true, Some(sn)) = (resp.clicked_by(PointerButton::Primary), snapped) {
                    match self.start.take() {
                        None => self.start = Some(sn),
                        Some(a) if (a.x - sn.x).abs() > 0.1 && (a.y - sn.y).abs() > 0.1 => {
                            let prj = prj.write();
                            let id = prj.new_id();
                            let (x, y) = (a.x.min(sn.x), a.y.min(sn.y));
                            let (w, h) = ((a.x - sn.x).abs(), (a.y - sn.y).abs());
                            let t = prj.layout.enclosures[ei].wall();
                            let (z, d) = match self.face {
                                Face::Plate => (-PLATE_THICKNESS, PLATE_THICKNESS),
                                Face::Door => (0.0, 2.0),
                                // Through the sheet of a mounting plane.
                                f @ Face::Plane(..) => {
                                    let sheet = panel::plane_of(&prj.layout.enclosures[ei], f).map_or(PLATE_THICKNESS, |pl| pl.thickness);
                                    (-sheet, sheet)
                                }
                                _ => (-t, t),
                            };
                            prj.layout.enclosures[ei].items.push(PanelItem { id, kind: ItemKind::Cutout, x, y, w, h, z, d, face: self.face, ..Default::default() });
                            self.select_item(id);
                        }
                        Some(_) => {}
                    }
                }
            }
            Tool::RoutingPath => {
                if let (true, Some(sn)) = (resp.clicked_by(PointerButton::Primary), snapped) {
                    if self.path_points.last().is_none_or(|l| !l.same(sn)) {
                        self.path_points.push(sn);
                    }
                }
                if (finish || enter) && self.path_points.len() >= 2 {
                    let id = self.add_routing_path(prj.write(), ei);
                    self.selected_object = Some(id);
                }
            }
            Tool::PipeRun => {
                if let (true, Some(sn)) = (resp.clicked_by(PointerButton::Primary), snapped) {
                    let q = ortho(self.path_points.last().copied(), sn);
                    if self.path_points.last().is_none_or(|l| !l.same(q)) {
                        self.path_points.push(q);
                    }
                }
                if (finish || enter) && self.path_points.len() >= 2 {
                    let points = std::mem::take(&mut self.path_points);
                    match panel::add_pipe_run(prj.write(), ei, self.face, &points, None, None, None) {
                        Ok(id) => self.selected_object = Some(id),
                        Err(e) => self.status = e,
                    }
                }
            }
            Tool::Reservation => {
                if let (true, Some(sn)) = (resp.clicked_by(PointerButton::Primary), snapped) {
                    match self.start.take() {
                        None => self.start = Some(sn),
                        Some(a) if (a.x - sn.x).abs() > 0.1 && (a.y - sn.y).abs() > 0.1 => {
                            let id = self.add_reservation(prj.write(), ei, a, sn);
                            self.selected_object = Some(id);
                        }
                        Some(_) => {}
                    }
                }
            }
            Tool::PlaceDevice(tag) => {
                if let (true, Some(q)) = (resp.clicked_by(PointerButton::Primary), plate) {
                    let prj = prj.write();
                    let size = panel::device_size(prj, &tag);
                    let on_floor = self.in_room && self.face == Face::Bottom;
                    let (w, h) = size.map(|s| (s.w, if on_floor { s.d } else { s.h })).unwrap_or((panel::DEFAULT_DEVICE.0, panel::DEFAULT_DEVICE.1));
                    if let Some(id) = panel::place_device_on(prj, ei, &tag, p(q.x - w / 2.0, q.y - h / 2.0), self.face) {
                        self.select_item(id);
                        let e = &prj.layout.enclosures[ei];
                        if e.item(id).is_some_and(|it| !panel::mount_ok(prj, e, it)) {
                            self.status = if on_floor {
                                tr_fmt!("{} does not stand on the floor: choose a part marked for floor mounting", tag)
                            } else {
                                tr_fmt!("{} is not made for wall mounting: place it on a mounting rail", tag)
                            };
                        }
                    }
                    // Continue with the next unplaced device.
                    let next = panel::devices_to_place(prj).into_iter().next();
                    self.set_tool(next.map(|d| Tool::PlaceDevice(d.tag)).unwrap_or(Tool::Select));
                }
            }
            Tool::Walls | Tool::InnerWalls => {}
            Tool::Paste => {
                if let (true, Some(q)) = (resp.clicked_by(PointerButton::Primary), plate) {
                    self.place_clip(prj.write(), db, ei, q);
                }
            }
            // A click on the face shown: the plane in front of it.
            Tool::Plane(kind) => {
                if resp.clicked_by(PointerButton::Primary) {
                    self.add_plane(prj.write(), kind);
                    self.set_tool(Tool::Select);
                }
            }
            Tool::Opening(opening) => {
                if let (true, Some(q)) = (resp.clicked_by(PointerButton::Primary), plate) {
                    let (w, _) = opening.size();
                    match panel::add_opening(prj.write(), ei, opening, self.face, Some(q.x - w / 2.0), None, None) {
                        Ok(id) => self.select_item(id),
                        Err(e) => self.status = e,
                    }
                }
            }
            Tool::Accessory(part) => {
                if let (true, Some(q)) = (resp.clicked_by(PointerButton::Primary), plate) {
                    let prj = prj.write();
                    if db.get(&part).is_some() {
                        parts::ensure_in_project(prj, db, &part);
                    }
                    let probe = panel::new_accessory(prj, &part, self.face, p(0.0, 0.0));
                    let h = if self.in_room && self.face == Face::Bottom { probe.d } else { probe.h };
                    if let Some(id) = panel::place_accessory(prj, ei, &part, self.face, p(q.x - probe.w / 2.0, q.y - h / 2.0)) {
                        if self.in_room {
                            self.put_into_schematic(prj, &part, id);
                        }
                        self.select_item(id);
                    }
                }
            }
            Tool::Macro(name) => {
                if let (true, Some(sn)) = (resp.clicked_by(PointerButton::Primary), snapped) {
                    let prj = prj.write();
                    if let Some(m) = panel::all_macros(prj).into_iter().find(|m| m.name == name) {
                        for it in m.items.iter().filter(|i| !i.part.is_empty()) {
                            if db.get(&it.part).is_some() {
                                parts::ensure_in_project(prj, db, &it.part);
                            }
                        }
                        let ids = panel::insert_macro(prj, ei, &m, self.face, sn);
                        self.selection = ids.into_iter().collect();
                        self.status = tr_fmt!("3D macro {} inserted", m.title());
                    }
                }
            }
        }
        if gestures.clicked(MouseAction::CancelTool, &resp, mods) && !moving_primary {
            if self.start.is_some() {
                self.start = None;
            } else {
                self.set_tool(Tool::Select);
            }
        }
        if menu {
            egui::Popup::context_menu(&resp).show(|ui| self.item_menu(ui, prj, ei, an));
        }

        // Draw
        let e = &prj.layout.enclosures[ei];
        painter.rect_filled(rect, 0.0, pal.canvas);
        let origin = rect.min + self.offset;
        let problems = panel::problems_of(&self.findings(prj, an, ei));
        let mut d = EguiDraw { painter: &painter, origin, zoom: self.zoom, pal: &pal, force: None, mirror, textures: None, links: Vec::new() };
        render::draw_enclosure(&mut d, e, self.face, self.door_inside, p(0.0, 0.0), 1.0, &self.selection, &problems, prj);
        let to_screen = |q: P| origin + vec2(mirror.map(|m| m - (q.x + fm.x)).unwrap_or(q.x + fm.x), q.y + fm.y) * self.zoom;
        for it in e.items.iter().filter(|i| i.face == self.face && self.linked.contains(&i.id) && !self.selection.contains(&i.id) && !self.hidden(i)) {
            let r = Rect::from_two_pos(to_screen(p(it.x, it.y)), to_screen(p(it.x + it.w, it.y + it.h)));
            painter.rect_stroke(r.expand(2.0), 2.0, Stroke::new(2.5, pal.highlight), egui::StrokeKind::Outside);
        }
        if self.show_heat && self.face == Face::Plate {
            let map = panel::thermal::heat_map(prj, e);
            let (pw, ph) = e.plate_size();
            let span = (map.max - map.min).max(1.0);
            for r in 0..map.rows {
                for c in 0..map.cols {
                    let (x, y) = (c as f32 * map.cell, r as f32 * map.cell);
                    let cell = Rect::from_two_pos(to_screen(p(x, y)), to_screen(p((x + map.cell).min(pw), (y + map.cell).min(ph))));
                    painter.rect_filled(cell, 0.0, heat_color((map.temps[r * map.cols + c] - map.min) / span).gamma_multiply(0.35));
                }
            }
            let hot = to_screen(map.hottest);
            painter.circle_stroke(hot, 6.0, Stroke::new(2.0, heat_color(1.0)));
            let label = tr_fmt!("{} °C (max.)", format!("{:.0}", map.max));
            painter.text(hot + vec2(9.0, 0.0), egui::Align2::LEFT_CENTER, label, egui::FontId::proportional(12.0), heat_color(1.0));
            let range = tr_fmt!("Air temperature {} … {} °C", format!("{:.0}", map.min), format!("{:.0}", map.max));
            painter.text(rect.left_bottom() + vec2(8.0, -8.0), egui::Align2::LEFT_BOTTOM, range, egui::FontId::proportional(12.0), pal.line);
        }
        // Cable ducts coloured by their fill level.
        if self.show_fill {
            let limit = prj.layout.duct_fill_limit;
            for f in an.duct_fill.iter().filter(|f| f.enclosure == ei) {
                let Some(d) = e.item(f.duct).filter(|d| d.face == self.face && !self.hidden(d)) else { continue };
                let r = Rect::from_two_pos(to_screen(p(d.x, d.y)), to_screen(p(d.x + d.w, d.y + d.h)));
                let color = fill_color(f.percent, limit);
                painter.rect_filled(r, 0.0, color.gamma_multiply(0.3));
                if r.width().min(r.height()) >= 12.0 {
                    painter.text(r.center(), egui::Align2::CENTER_CENTER, format!("{:.0} %", f.percent), egui::FontId::proportional(11.0), color);
                }
            }
        }
        // Routing paths, reservations and the routed cables and tubes over the plate; the
        // pipe runs of a room's face.
        if self.face == Face::Plate {
            self.draw_routing_2d(&painter, prj, ei, &to_screen);
        } else if self.in_room {
            self.draw_pipe_runs(&painter, prj, ei, &to_screen);
        }
        if self.routes_on_face(prj, ei) {
            self.draw_routes_2d(&painter, prj, an, ei, &to_screen);
        }
        self.draw_grips_2d(&resp, &painter, &pal, prj, ei);
        // Wires on the face shown: the routes on the plate, or on the door from the door
        // devices to the hinge.
        let face = self.face;
        let selected_wire = self.wire_index(an).filter(|i| !an.wiring[*i].paths_in(ei, face).is_empty());
        // The wiring of the door is behind it: seen from the front only the selected wire.
        let show_wires = self.show_wires && !(face == Face::Door && !self.door_inside);
        if show_wires || selected_wire.is_some() {
            // Other wires are dimmed while one is selected.
            let normal = if selected_wire.is_some() { WIRE_COLOR.gamma_multiply(0.25) } else { WIRE_COLOR.gamma_multiply(0.7) };
            for (i, w) in an.wiring.iter().enumerate().filter(|(_, w)| w.in_enclosure(ei)) {
                if Some(i) != selected_wire && show_wires {
                    for path in w.paths_in(ei, face) {
                        let pts: Vec<Pos2> = path.iter().map(|q| to_screen(*q)).collect();
                        painter.add(Shape::line(pts, Stroke::new(1.0, normal)));
                    }
                }
            }
        }
        if let Some(i) = selected_wire {
            let w = &an.wiring[i];
            for path in w.paths_in(ei, face) {
                let pts: Vec<Pos2> = path.iter().map(|q| to_screen(*q)).collect();
                painter.add(Shape::line(pts.clone(), Stroke::new(3.0, wire_highlight())));
                for end in [pts.first(), pts.last()].into_iter().flatten() {
                    painter.circle_filled(*end, 4.5, wire_highlight());
                }
            }
            // The connected devices on this face
            for id in [w.items.0, w.items.1] {
                if let Some(it) = e.item(id).filter(|it| it.face == face) {
                    let r = Rect::from_two_pos(to_screen(p(it.x, it.y)), to_screen(p(it.x + it.w, it.y + it.h)));
                    painter.rect_filled(r, 0.0, wire_highlight().gamma_multiply(0.18));
                    painter.rect_stroke(r.expand(2.0), 2.0, Stroke::new(2.5, wire_highlight()), egui::StrokeKind::Outside);
                }
            }
        }
        // The installation zones of a wall of a room, see-through.
        if self.show_zones && e.is_room() && matches!(self.face, Face::Wall(_) | Face::Inner(..)) {
            let zones = openecraft_core::routing3d::flush::wall_zones(e, self.face, &prj.layout.routing);
            let band = |x0: f32, y0: f32, x1: f32, y1: f32, kind| {
                let r = Rect::from_two_pos(to_screen(p(x0, y0)), to_screen(p(x1, y1)));
                painter.rect_filled(r, 0.0, scene3d::zone_color(kind).gamma_multiply(0.25));
            };
            for l in &zones.horizontal {
                for &(x0, x1) in &l.stretches {
                    band(x0, l.at - l.half, x1, l.at + l.half, prj.layout.routing.zones[l.zone].kind);
                }
            }
            for l in &zones.vertical {
                for &(y0, y1) in &l.stretches {
                    band(l.at - l.half, y0, l.at + l.half, y1, prj.layout.routing.zones[l.zone].kind);
                }
            }
        }
        // A wall under a sloped ceiling: the line where it ends, the part above it shaded.
        if let Some(line) = panel::roofs::ceiling(prj, ei).and_then(|c| panel::roofs::wall_line(e, &c, self.face)) {
            let pts: Vec<Pos2> = line.iter().map(|q| to_screen(p(q[0], q[1]))).collect();
            let top = to_screen(p(0.0, 0.0)).y;
            for w in pts.windows(2) {
                let quad = vec![egui::pos2(w[0].x, top), egui::pos2(w[1].x, top), w[1], w[0]];
                painter.add(egui::Shape::convex_polygon(quad, pal.ghost.gamma_multiply(0.25), Stroke::NONE));
            }
            painter.add(egui::Shape::line(pts, Stroke::new(2.0, crate::style::warning())));
        }
        // Connection points of the selected device.
        if let [id] = self.selection.iter().copied().collect::<Vec<_>>()[..] {
            if let Some(it) = e.item(id).filter(|it| it.kind == ItemKind::Device && it.face == self.face) {
                let ink = ui.visuals().text_color();
                for pt in panel::device_points(prj, it) {
                    let c = to_screen(p(pt.pos[0], pt.pos[1]));
                    let dir = match pt.exit {
                        openecraft_core::parts::Exit::Up => vec2(0.0, -1.0),
                        openecraft_core::parts::Exit::Down => vec2(0.0, 1.0),
                        openecraft_core::parts::Exit::Left => vec2(-1.0, 0.0),
                        openecraft_core::parts::Exit::Right => vec2(1.0, 0.0),
                        openecraft_core::parts::Exit::Front => vec2(0.0, 0.0),
                    };
                    painter.line_segment([c, c + dir * 9.0], Stroke::new(1.5, WIRE_COLOR));
                    if pt.exact {
                        painter.circle_filled(c, 3.0, WIRE_COLOR);
                    } else {
                        painter.circle_stroke(c, 3.0, Stroke::new(1.5, WIRE_COLOR));
                    }
                    if self.zoom >= 2.0 {
                        let name = if pt.terminal.is_empty() { pt.pin.clone() } else { format!("{}:{}", pt.terminal, pt.pin) };
                        painter.text(c - dir * 4.0, egui::Align2::CENTER_CENTER, name, egui::FontId::monospace(10.0), ink);
                    }
                }
            }
        }
        // Previews
        let mut g = EguiDraw { painter: &painter, origin, zoom: self.zoom, pal: &pal, force: Some(Ink::Ghost), mirror, textures: None, links: Vec::new() };
        let m = fm;
        match (&self.tool, snapped, plate) {
            (Tool::RoutingPath, Some(sn), _) => {
                let mut pts: Vec<Pos2> = self.path_points.iter().map(|q| to_screen(*q)).collect();
                pts.push(to_screen(sn));
                painter.add(Shape::line(pts, Stroke::new((self.path_width * self.zoom).max(2.0), PATH_COLOR.gamma_multiply(0.4))));
                if !self.path_points.is_empty() {
                    let len: f32 = self.path_points.windows(2).map(|s| s[0].dist(s[1])).sum::<f32>() + self.path_points.last().map(|l| l.dist(sn)).unwrap_or(0.0);
                    self.status = tr_fmt!("Routing path {} mm – double-click or Enter to finish", format!("{len:.0}"));
                }
            }
            (Tool::PipeRun, Some(sn), _) => {
                let next = ortho(self.path_points.last().copied(), sn);
                let mut pts: Vec<Pos2> = self.path_points.iter().map(|q| to_screen(*q)).collect();
                pts.push(to_screen(next));
                painter.add(Shape::line(pts, Stroke::new((panel::PIPE_RUN_WIDTH * self.zoom).max(2.0), routing_ui::PIPE_COLOR.gamma_multiply(0.4))));
                if !self.path_points.is_empty() {
                    let len: f32 = self.path_points.windows(2).map(|s| s[0].dist(s[1])).sum::<f32>() + self.path_points.last().map(|l| l.dist(next)).unwrap_or(0.0);
                    self.status = tr_fmt!("Pipe run {} mm – double-click or Enter to finish", format!("{len:.0}"));
                }
            }
            (Tool::Reservation, Some(sn), _) => {
                if let Some(a) = self.start {
                    let r = Rect::from_two_pos(to_screen(a), to_screen(sn));
                    painter.rect_filled(r, 0.0, RESERVE_COLOR.gamma_multiply(0.25));
                }
            }
            (Tool::Cutout, Some(sn), _) => {
                if let Some(a) = self.start {
                    g.rect(a + m, sn + m, 0.5, Ink::Ghost, false);
                    self.status = tr_fmt!("Cutout {} × {} mm", format!("{:.0}", (sn.x - a.x).abs()), format!("{:.0}", (sn.y - a.y).abs()));
                }
                let c = to_screen(sn);
                painter.line_segment([c - vec2(8.0, 0.0), c + vec2(8.0, 0.0)], Stroke::new(1.0, pal.ghost));
                painter.line_segment([c - vec2(0.0, 8.0), c + vec2(0.0, 8.0)], Stroke::new(1.0, pal.ghost));
            }
            (Tool::Rail | Tool::Duct | Tool::Busbar, Some(sn), _) => {
                if let Some(a) = self.start {
                    let (kind, part) = self.profile_here().unwrap_or((ItemKind::Duct, panel::DUCT_PART.into()));
                    let pd = prj.parts.iter().find(|x| x.number == part).or_else(|| db.get(&part)).or_else(|| parts::catalog().iter().find(|x| x.number == part));
                    let (pw, _) = panel::part_profile(kind, pd);
                    let horizontal = (sn.x - a.x).abs() >= (sn.y - a.y).abs();
                    let (r0, r1) = if horizontal {
                        (p(a.x.min(sn.x), a.y - pw / 2.0), p(a.x.max(sn.x), a.y + pw / 2.0))
                    } else {
                        (p(a.x - pw / 2.0, a.y.min(sn.y)), p(a.x + pw / 2.0, a.y.max(sn.y)))
                    };
                    g.rect(r0 + m, r1 + m, 0.5, Ink::Ghost, false);
                    let len = if horizontal { (sn.x - a.x).abs() } else { (sn.y - a.y).abs() };
                    self.status = tr_fmt!("Length {} mm", format!("{len:.0}"));
                }
                let c = to_screen(sn);
                painter.line_segment([c - vec2(8.0, 0.0), c + vec2(8.0, 0.0)], Stroke::new(1.0, pal.ghost));
                painter.line_segment([c - vec2(0.0, 8.0), c + vec2(0.0, 8.0)], Stroke::new(1.0, pal.ghost));
            }
            (Tool::Accessory(part), _, Some(q)) => {
                let pd = prj.parts.iter().chain(parts::catalog()).find(|x| &x.number == part);
                let [w, h, _] = pd.and_then(|x| x.size()).unwrap_or([panel::DEFAULT_DEVICE.0, panel::DEFAULT_DEVICE.1, 0.0]);
                let (x, y) = (panel::snap(q.x - w / 2.0), panel::snap(q.y - h / 2.0));
                g.rect(p(x, y) + m, p(x + w, y + h) + m, 0.6, Ink::Ghost, false);
            }
            (Tool::PlaceDevice(tag), _, Some(q)) => {
                let (w, h) = panel::device_size(prj, tag).map(|s| (s.w, s.h)).unwrap_or((panel::DEFAULT_DEVICE.0, panel::DEFAULT_DEVICE.1));
                let ghost = panel::device_preview(prj,e,tag,p(q.x-w/2.,q.y-h/2.),self.face);
                g.rect(p(ghost.x, ghost.y) + m, p(ghost.x + ghost.w, ghost.y + ghost.h) + m, 0.6, Ink::Ghost, false);
                g.text(ghost.center() + m, tag, (w.min(h) * 0.22).clamp(3.0, 9.0), openecraft_core::symbols::Anchor::Center, render::VAnchor::Middle, Ink::Ghost);
            }
            (Tool::Paste, _, Some(q)) => {
                if let Some(clip) = &self.clip {
                    let at = paste_corner(clip, q);
                    for it in &clip.items {
                        let a = p(at.x + it.x, at.y + it.y);
                        g.rect(a + m, p(a.x + it.w, a.y + it.h) + m, 0.6, Ink::Ghost, false);
                    }
                }
            }
            _ => {}
        }
        if let Some(q) = plate {
            if self.start.is_none() && !resp.clicked() {
                self.status = tr_fmt!("X {}  Y {} mm · {}", format!("{:.0}", q.x), format!("{:.0}", q.y), self.face.title());
            }
        }
        if let Some(item) = selected_profile(e, &self.selection, self.face).filter(|i| !self.hidden(i)) {
            let (start, end) = item.center_line();
            for point in [start, end] {
                let point = to_screen(point);
                painter.circle_filled(point, 4.0, ui.visuals().selection.bg_fill);
                painter.circle_stroke(point, 4.0, Stroke::new(1.5, pal.line));
            }
        }
        // An accessory dragged from the parts management: where it fits.
        let zoom = self.zoom;
        let screen = move |q: P| origin + vec2(mirror.map(|m| m - (q.x + fm.x)).unwrap_or(q.x + fm.x), q.y + fm.y) * zoom;
        self.accessory_drop_2d(ui, &resp, prj, ei, plate, &screen);
        if self.text_mode() {
            self.draw_text_mode(ui, &painter, &pal, prj, ei, rect);
        }
    }

    /// The control points of the selected wire, cable or tube on the face shown: a right
    /// click on one or on a wire, cable or tube keeps it for the context menu, a drag
    /// moves one. True where that took the input.
    fn control_points_2d(&mut self, ui: &egui::Ui, resp: &egui::Response, prj: &mut CopyOnWrite<'_>, ei: usize, rect: Rect, an: &Analysis) -> bool {
        let (face, offset, zoom, tol) = (self.face, self.offset, self.zoom, 6.0 / self.zoom);
        let fm = prj.layout.enclosures[ei].face_offset(face);
        let mirror = self.mirror(&prj.layout.enclosures[ei]);
        let to_plate = move |s: Pos2| {
            let x = (s.x - rect.min.x - offset.x) / zoom;
            p(mirror.map(|m| m - x).unwrap_or(x) - fm.x, (s.y - rect.min.y - offset.y) / zoom - fm.y)
        };
        let routes_here = self.routes_on_face(prj, ei);
        let pos = panel::positions(&prj.layout);
        let to_screen = move |q: P| {
            let x = q.x + fm.x;
            Pos2::new(rect.min.x + offset.x + mirror.map(|m| m - x).unwrap_or(x) * zoom, rect.min.y + offset.y + (q.y + fm.y) * zoom)
        };
        let lineup = panel::lineup_of(&prj.layout, ei);
        let handles: Vec<(Pos2, routing_ui::Handle)> = if routes_here { self.control_handles(prj, an) } else { Vec::new() }
            .into_iter()
            .filter(|h| lineup.contains(&h.enclosure))
            .map(|h| (to_screen(routing_ui::face_xy(prj, &pos, ei, face, h.at)), h))
            .collect();
        let handle_at = |s: Pos2| routing_ui::handle_near(&handles, s);
        if resp.secondary_clicked() && self.drag.is_none() {
            self.route_menu = None;
            if let Some(s) = resp.interact_pointer_pos() {
                if let (Some(h), Some(key)) = (handle_at(s), self.control_key(an)) {
                    self.route_menu = Some(routing_ui::RouteMenu { key, at: h.at, handle: Some(h.index) });
                } else if let Some(key) = if routes_here { self.pick_route_2d(prj, an, ei, to_plate(s), tol) } else { None } {
                    self.route_menu = self.route_point_2d(prj, an, ei, &key, to_plate(s)).map(|(at, _)| routing_ui::RouteMenu { key, at, handle: None });
                }
            }
        }
        if resp.drag_started_by(PointerButton::Primary) && self.drag.is_none() {
            let origin = ui.input(|i| i.pointer.press_origin()).unwrap_or(rect.center());
            if let (Some(h), Some(key)) = (handle_at(origin), self.control_key(an)) {
                self.control_drag = Some(routing_ui::ControlDrag { key, index: h.index, at: h.at, from: h.at, view: None });
            }
        }
        if self.control_drag.is_some() {
            let ptr = ui.input(|i| i.pointer.hover_pos()).or_else(|| resp.interact_pointer_pos());
            if let (Some(d), Some(ptr)) = (self.control_drag.as_mut(), ptr) {
                let q = to_plate(ptr);
                d.at = routing_ui::moved_on_face(prj, &pos, ei, face, d.from, p(panel::snap(q.x), panel::snap(q.y)));
                let shift = routing_ui::face_xy(prj, &pos, ei, face, d.at) - routing_ui::face_xy(prj, &pos, ei, face, d.from);
                self.status = format!("ΔX {:.0}  ΔY {:.0} mm", shift.x, shift.y);
            }
            if !ui.input(|i| i.pointer.button_down(PointerButton::Primary)) {
                self.drop_control(prj.write(), an);
            }
            return true;
        }
        self.route_menu.is_some() && resp.secondary_clicked()
    }

    fn select_and_move(&mut self, ui: &egui::Ui, resp: &egui::Response, prj: &mut CopyOnWrite<'_>, ei: usize, rect: Rect, an: &Analysis) {
        let gestures = crate::gestures::get(ui.ctx());
        let mods = ui.input(|i| i.modifiers);
        let shift = gestures.held(Role::AddToSelection, mods);
        let tol = 6.0 / self.zoom;
        let face = self.face;
        let inside = self.door_inside;
        let hidden = move |i: &PanelItem| hidden_behind_door(inside, i);
        let hit = |e: &Enclosure, q: P| item_at(e, face, inside, q, tol);
        let (offset, zoom, fm) = (self.offset, self.zoom, prj.layout.enclosures[ei].face_offset(face));
        let mirror = self.mirror(&prj.layout.enclosures[ei]);
        let to_plate = move |s: Pos2| {
            let x = (s.x - rect.min.x - offset.x) / zoom;
            p(mirror.map(|m| m - x).unwrap_or(x) - fm.x, (s.y - rect.min.y - offset.y) / zoom - fm.y)
        };
        if self.drag.is_none() && resp.hovered() {
            if let (Some(ptr), Some(item)) = (resp.hover_pos(), selected_profile(&prj.layout.enclosures[ei], &self.selection, face)) {
                if !hidden(item) && profile_end_hit(item, to_plate(ptr), 8.0 / zoom).is_some() {
                    ui.ctx().set_cursor_icon(if item.horizontal() {
                        egui::CursorIcon::ResizeHorizontal
                    } else {
                        egui::CursorIcon::ResizeVertical
                    });
                }
            }
        }
        // A right click selects the item under the pointer for the context menu.
        if resp.secondary_clicked() && self.drag.is_none() {
            let e = &prj.layout.enclosures[ei];
            if let Some(id) = resp.interact_pointer_pos().and_then(|s| hit(e, to_plate(s))).filter(|id| !self.selection.contains(id)) {
                self.select_assembly(e, id);
            }
        }
        if resp.drag_started_by(PointerButton::Primary) {
            let origin = ui.input(|i| i.pointer.press_origin()).unwrap_or(rect.center());
            let q = to_plate(origin);
            let e = &prj.layout.enclosures[ei];
            let resize = selected_profile(e, &self.selection, face)
                .filter(|i| !hidden(i))
                .and_then(|i| profile_end_hit(i, q, 8.0 / self.zoom).map(|end| ProfileResize { id: i.id, end, original: i.clone() }));
            if let Some(resize) = resize {
                self.selected_wire = None;
                self.drag = Some(MoveDrag { start: q, originals: Vec::new(), resize: Some(resize) });
            } else if let Some(id) = hit(e, q) {
                self.selected_wire = None;
                if !self.selection.contains(&id) {
                    if !shift {
                        self.selection.clear();
                    }
                    self.selection.extend(with_group(e, id));
                }
                // Devices mounted on a moved rail move with it.
                let mut ids = self.selection.clone();
                for rail in e.items.iter().filter(|i| i.kind == ItemKind::Rail && self.selection.contains(&i.id)) {
                    for dev in e.items.iter().filter(|i| i.seated_on(rail)) {
                        ids.insert(dev.id);
                    }
                }
                let originals = e.items.iter().filter(|i| ids.contains(&i.id)).map(|i| (i.id, i.x, i.y)).collect();
                self.drag = Some(MoveDrag { start: q, originals, resize: None });
            }
        }
        // The items are put where the pointer is: a frame it did not move in writes nothing.
        if ui.input(|i| i.pointer.button_down(PointerButton::Primary) && i.pointer.delta() != Vec2::ZERO) {
            let ptr = ui.input(|i| i.pointer.hover_pos()).or_else(|| resp.interact_pointer_pos());
            if let (Some(drag), Some(ptr)) = (&self.drag, ptr) {
                let q = to_plate(ptr);
                let e = &mut prj.write().layout.enclosures[ei];
                if let Some(resize) = &drag.resize {
                    if let Some(item) = e.items.iter_mut().find(|i| i.id == resize.id) {
                        let coordinate = if resize.original.horizontal() { q.x } else { q.y };
                        resize_profile_end(item, &resize.original, resize.end, coordinate);
                    }
                } else {
                    let dx = panel::snap(q.x - drag.start.x);
                    let dy = panel::snap(q.y - drag.start.y);
                    for (id, x0, y0) in &drag.originals {
                        if let Some(it) = e.items.iter_mut().find(|i| i.id == *id) {
                            it.x = x0 + dx;
                            it.y = y0 + dy;
                        }
                    }
                    // Devices that are moved on their own snap onto rails.
                    let moved: Vec<u64> = drag.originals.iter().map(|o| o.0).collect();
                    let moving_rails = e.items.iter().any(|i| i.kind == ItemKind::Rail && moved.contains(&i.id));
                    if !moving_rails {
                        let single = moved.len() == 1;
                        for id in moved {
                            if let Some(idx) = e.items.iter().position(|i| i.id == id) {
                                let mut it = e.items[idx].clone();
                                if single { panel::snap_device(e, &mut it); } else { panel::snap_to_rail(e, &mut it); }
                                e.items[idx] = it;
                            }
                        }
                    }
                    self.status = format!("ΔX {dx:.0}  ΔY {dy:.0} mm");
                }
            }
        }
        let pointer = ui.input(|i| i.pointer.hover_pos()).map(to_plate);
        self.rotate_while_moving(ui, prj, ei, pointer);
        let primary_released = ui.input(|i| {
            i.events.iter().any(|event| matches!(
                event,
                egui::Event::PointerButton {
                    button: PointerButton::Primary,
                    pressed: false,
                    ..
                }
            ))
        });
        if resp.drag_stopped_by(PointerButton::Primary) || primary_released {
            if let Some(drag) = self.drag.take() {
                let changed = drag
                    .resize
                    .as_ref()
                    .map(|r| vec![r.id])
                    .unwrap_or_else(|| drag.originals.iter().map(|o| o.0).collect());
                panel::capture_anchors(&mut prj.write().layout.enclosures[ei], &changed);
            }
        }

        if resp.clicked_by(PointerButton::Primary) {
            if let Some(ptr) = resp.interact_pointer_pos() {
                let q = to_plate(ptr);
                let e = &prj.layout.enclosures[ei];
                let item = hit(e, q);
                let on_device = item.and_then(|id| e.item(id)).map(|i| i.kind == ItemKind::Device).unwrap_or(false);
                // Wires lie on top of ducts and rails, devices on top of wires.
                if self.show_wires && !(face == Face::Door && !inside) && !on_device && !shift {
                    let candidates = panel::wires_at(&an.wiring, ei, face, q, tol);
                    if !candidates.is_empty() {
                        self.pick_wire(an, &candidates);
                        return;
                    }
                    // Cables and tubes under the wires; clicking again steps through them.
                    let cables = if face == Face::Plate { self.cables_at(prj, an, ei, q, tol) } else { Vec::new() };
                    let current = self.selected_route.as_ref().and_then(|k| an.routing.items.iter().position(|i| &i.key == k));
                    if let Some(i) = panel::next_candidate(&cables, current) {
                        self.select_route(an, &an.routing.items[i].key);
                        return;
                    }
                }
                self.selected_wire = None;
                let alt = gestures.held(Role::SingleItem, mods);
                match item {
                    Some(id) if shift => {
                        if !self.selection.remove(&id) {
                            self.selection.insert(id);
                        }
                    }
                    // Alt: the single item of an assembly.
                    Some(id) if alt => self.select_item(id),
                    Some(id) => self.select_assembly(e, id),
                    None if !shift => self.deselect(),
                    None => {}
                }
            }
        }
    }

    fn rotate_while_moving(&mut self, ui: &egui::Ui, prj: &mut CopyOnWrite<'_>, ei: usize, pointer: Option<P>) {
        if !ui.input(|i| i.pointer.button_down(PointerButton::Primary)) {
            return;
        }
        let gestures = crate::gestures::get(ui.ctx());
        let rotations: Vec<bool> = ui.input(|i| gestures.presses(MouseAction::RotateWhileMoving, &i.events)).into_iter().map(|m| gestures.held(Role::RotateBack, m)).collect();
        for counter_clockwise in rotations {
            let Some(drag) = &self.drag else { continue };
            let ids: Vec<u64> = drag.originals.iter().map(|original| original.0).collect();
            let orientations: HashMap<u64, panel::PanelRotation> = prj.layout.enclosures[ei]
                .items
                .iter()
                .filter(|item| ids.contains(&item.id) && matches!(item.kind, ItemKind::Device | ItemKind::Accessory))
                .map(|item| (item.id, panel::device_rotation(prj, item)))
                .collect();
            let e = &mut prj.write().layout.enclosures[ei];
            for item in e.items.iter_mut().filter(|item| ids.contains(&item.id)) {
                for _ in 0..if counter_clockwise { 3 } else { 1 } {
                    item.rotate();
                }
                if let Some(orientation) = orientations.get(&item.id) {
                    let delta = if counter_clockwise { 270 } else { 90 };
                    item.rotation = Some(panel::PanelRotation::from_degrees(orientation.degrees() + delta).unwrap());
                }
            }
            let originals = e
                .items
                .iter()
                .filter(|item| ids.contains(&item.id))
                .map(|item| (item.id, item.x, item.y))
                .collect();
            if let (Some(drag), Some(pointer)) = (&mut self.drag, pointer) {
                drag.start = pointer;
                drag.originals = originals;
            }
        }
    }
}

/// The project has a site to show: buildings, rooms or a plot.
pub fn has_site(layout: &panel::Layout) -> bool {
    !layout.buildings.is_empty() || !panel::rooms(layout).is_empty() || !layout.plot.is_default()
}

/// Items behind the door (cable ducts) are hidden in its front view: they cannot be
/// picked there.
fn hidden_behind_door(inside: bool, it: &PanelItem) -> bool {
    it.face == Face::Door && !inside && it.kind == ItemKind::Duct
}

/// The item at `q` on a face, the top layer first: devices, busbars, ducts, rails,
/// cutouts.
fn item_at(e: &Enclosure, face: Face, inside: bool, q: P, tol: f32) -> Option<u64> {
    let mut items: Vec<&PanelItem> = e.items.iter().filter(|i| i.face == face && !hidden_behind_door(inside, i) && i.rect().expand(tol).contains(q)).collect();
    items.sort_by_key(|i| std::cmp::Reverse(i.kind.layer()));
    items.first().map(|i| i.id)
}

/// Top left corner of the copied items with the pointer at `q` in their middle: moved
/// from where they were by steps of the grid.
fn paste_corner(clip: &panel::PanelClip, q: P) -> P {
    p(clip.x + panel::snap(q.x - clip.w / 2.0 - clip.x), clip.y + panel::snap(q.y - clip.h / 2.0 - clip.y))
}


/// Dissolves the groups of the items (all members leave them).
fn ungroup(e: &mut Enclosure, ids: &[u64]) {
    let groups: HashSet<u64> = e.items.iter().filter(|i| ids.contains(&i.id) && i.group != 0).map(|i| i.group).collect();
    for it in e.items.iter_mut().filter(|i| groups.contains(&i.group)) {
        it.group = 0;
    }
    e.groups.retain(|g| !groups.contains(&g.id));
}

fn rotate(e: &mut Enclosure, sel: &BTreeSet<u64>) {
    panel::rotate_items(e,&sel.iter().copied().collect::<Vec<_>>());
}

/// Blue (cool) over yellow to red (hot) for 0 … 1.
fn heat_color(f: f32) -> Color32 {
    let f = f.clamp(0.0, 1.0);
    let lerp = |a: u8, b: u8, t: f32| (a as f32 + (b as f32 - a as f32) * t) as u8;
    if f < 0.5 {
        let t = f * 2.0;
        Color32::from_rgb(lerp(40, 240, t), lerp(110, 210, t), lerp(230, 40, t))
    } else {
        let t = (f - 0.5) * 2.0;
        Color32::from_rgb(lerp(240, 220, t), lerp(210, 40, t), lerp(40, 30, t))
    }
}

/// Green below 80 % of the limit, orange up to the limit, red above.
fn fill_color(percent: f32, limit: f32) -> Color32 {
    if percent > limit {
        crate::style::error()
    } else if percent > 0.8 * limit {
        crate::style::warning()
    } else {
        crate::style::ok()
    }
}

fn end_kind(kind: panel::EndKind) -> &'static str {
    match kind {
        panel::EndKind::Exact => tr("connection point"),
        panel::EndKind::Generated => tr("connection point (generated)"),
        panel::EndKind::Centre => tr("device centre"),
    }
}


/// What a face of a room carries: "1 rail, 2 devices, 1 door" (only what is there).
fn face_summary(items: &[&PanelItem]) -> String {
    let count = |f: &dyn Fn(&PanelItem) -> bool| items.iter().filter(|i| f(i)).count();
    let rails = count(&|i| i.kind == ItemKind::Rail);
    let ducts = count(&|i| i.kind == ItemKind::Duct);
    let doors = count(&|i| i.opening == Opening::Door);
    let windows = count(&|i| i.opening == Opening::Window);
    let devices = items.len() - rails - ducts - doors - windows;
    let parts: Vec<String> = [
        (rails, tr("1 rail"), tr_fmt!("{} rails", rails)),
        (ducts, tr("1 cable duct"), tr_fmt!("{} cable ducts", ducts)),
        (devices, tr("1 device"), tr_fmt!("{} devices", devices)),
        (doors, tr("1 door"), tr_fmt!("{} doors", doors)),
        (windows, tr("1 window"), tr_fmt!("{} windows", windows)),
    ]
    .into_iter()
    .filter(|(n, ..)| *n > 0)
    .map(|(n, one, many)| if n == 1 { one.to_string() } else { many })
    .collect();
    if parts.is_empty() { tr("empty").to_string() } else { parts.join(", ") }
}

/// What a cut took from the panel layout ([`PanelUi::cut_items`]).
pub struct Cut {
    pub clip: panel::PanelClip,
    /// The devices among the items cut: back to the devices to place.
    pub devices: usize,
}

#[cfg(test)]
mod tests;
