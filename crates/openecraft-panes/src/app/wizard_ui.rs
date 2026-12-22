//! The meter cabinet wizard (File › New): the answers of `openecraft_core::project_wizard`
//! step by step, the plan worked out again after every change and shown with the
//! front of the cabinets, and the project created from it.

use egui::RichText;
use openecraft_core::grid::{self, Profile};
use openecraft_core::model::electrical::Earthing;
use openecraft_core::parts::cabinet::{self, MeterMounting, PanelRole, Role};
use openecraft_core::parts::Part;
use openecraft_core::project_wizard::{self as wizard, Building, Metering, Plan, Wizard};
use openecraft_i18n::{tr, tr_fmt};

#[derive(Default)]
pub struct WizardUi {
    pub state: Option<State>,
}

pub struct State {
    pub step: usize,
    pub w: Wizard,
    pub parts: Vec<Part>,
    pub plan: Plan,
    /// The answers the plan was worked out for.
    pub planned: Wizard,
    pub makers: Makers,
    /// Name of a grid operator the list lacks, being typed.
    pub new_operator: String,
}

/// The manufacturers to choose from for each role.
pub struct Makers {
    pub cabinet: Vec<String>,
    pub main_breaker: Vec<String>,
    pub protection: Vec<String>,
    pub surge: Vec<String>,
}

impl WizardUi {
    /// Opens the wizard with the grid operator profiles the project brings along.
    pub fn open(&mut self, profiles: Vec<Profile>) {
        let parts = wizard::catalog();
        let w = Wizard { profiles, date: openecraft_ui::io::today(), ..Default::default() };
        let mut protection = wizard::makers(&parts, Role::Breaker);
        protection.retain(|m| wizard::makers(&parts, Role::ResidualCurrent).contains(m));
        let makers = Makers {
            cabinet: wizard::cabinet_makers(&parts),
            main_breaker: wizard::makers(&parts, Role::MainBreaker),
            protection,
            surge: wizard::makers(&parts, Role::Surge),
        };
        let plan = wizard::plan(&w, &parts);
        self.state = Some(State { step: 0, planned: planned(&w), w, parts, plan, makers, new_operator: String::new() });
    }
}

/// The answers that change the plan.
pub fn planned(w: &Wizard) -> Wizard {
    Wizard { name: String::new(), date: String::new(), site: Default::default(), ..w.clone() }
}

/// Titles of the steps.
pub fn steps() -> [&'static str; 6] {
    [tr("Location"), tr("Building"), tr("Manufacturers"), tr("Cabinet"), tr("Circuits"), tr("Summary")]
}

pub const NETWORKS: [Earthing; 4] = [Earthing::TnCS, Earthing::TnS, Earthing::TnC, Earthing::Tt];

pub fn combo<T: PartialEq + Clone>(ui: &mut egui::Ui, id: &str, value: &mut T, options: &[(T, String)]) {
    let shown = options.iter().find(|(v, _)| v == value).map(|(_, t)| t.clone()).unwrap_or_default();
    egui::ComboBox::from_id_salt(id).selected_text(shown).width(260.0).show_ui(ui, |ui| {
        for (v, t) in options {
            ui.selectable_value(value, v.clone(), t);
        }
    });
}

/// The user answers for the data the wizard works with.
pub fn responsibility(ui: &mut egui::Ui) {
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.colored_label(crate::style::warning(), RichText::new(tr("You are responsible for the data")).strong());
        ui.label(tr("The rules of the grid operators, the operators suggested for a postcode and the part data of the manufacturers are collected with care, but they can be incomplete, out of date or wrong. You are responsible for their correctness and for the planning: check them against the current documents of your grid operator and of the manufacturers before you order or build."));
    });
    ui.add_space(6.0);
}

pub fn location(ui: &mut egui::Ui, w: &mut Wizard, new_operator: &mut String) {
    responsibility(ui);
    let lib = grid::merged(&w.profiles);
    egui::Grid::new("wizard_location").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
        ui.label(tr("Country"));
        let countries: Vec<(String, String)> = grid::countries(&lib).into_iter().map(|(c, n)| (c.clone(), n)).collect();
        let before = w.country.clone();
        combo(ui, "wizard_country", &mut w.country, &countries);
        if w.country != before {
            w.operator.clear();
        }
        ui.end_row();
        ui.label(tr("Street"));
        ui.add(openecraft_ui::ui_kit::text_field(ui, &mut w.site.street, 260.0));
        ui.end_row();
        ui.label(tr("Postcode"));
        ui.add(egui::TextEdit::singleline(&mut w.site.postcode).desired_width(100.0));
        ui.end_row();
        ui.label(tr("Town"));
        ui.add(openecraft_ui::ui_kit::text_field(ui, &mut w.site.town, 260.0));
        ui.end_row();
        ui.label(tr("Grid operator"));
        let mut options = vec![(String::new(), tr("None: national rules only").to_string())];
        options.extend(grid::operators(&lib, &w.country).into_iter().map(|p| (p.id.clone(), p.name.clone())));
        combo(ui, "wizard_operator", &mut w.operator, &options);
        ui.end_row();
        ui.label(tr("Other grid operator"));
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(new_operator).hint_text(tr("Name, if it is not in the list")).desired_width(200.0));
            let name = new_operator.trim().to_string();
            if ui.add_enabled(!name.is_empty() && !w.country.is_empty(), egui::Button::new(tr("Add"))).clicked() {
                w.operator = match grid::operator_named(&lib, &w.country, &name) {
                    Some(p) => p.id.clone(),
                    None => {
                        let p = grid::own_profile(&lib, &w.country, &name);
                        let id = p.id.clone();
                        w.profiles.push(p);
                        id
                    }
                };
                new_operator.clear();
            }
        });
        ui.end_row();
        ui.label(tr("Network system"));
        let networks: Vec<(Earthing, String)> = NETWORKS.iter().map(|e| (*e, grid::earthing_code(*e).to_string())).collect();
        combo(ui, "wizard_network", &mut w.network, &networks);
        ui.end_row();
        ui.label(tr("Service fuse"));
        ui.horizontal(|ui| {
            ui.add(egui::DragValue::new(&mut w.service_fuse).range(25.0..=400.0).clamp_existing_to_range(false).speed(1.0));
            ui.label("A");
        });
        ui.end_row();
    });
    let current = w.operator.clone();
    let lib = grid::merged(&w.profiles);
    let found = grid::lookup(&lib, &w.country, &w.site.postcode, &w.site.town);
    if found.is_empty() && w.operator.is_empty() && !(w.site.postcode.trim().is_empty() && w.site.town.trim().is_empty()) {
        ui.weak(tr("No grid operator is known for this site: choose yours in the list or enter its name."));
    }
    for (p, by) in found.iter().filter(|(p, _)| p.id != current) {
        ui.horizontal(|ui| {
            let why = match by {
                grid::Match::Postcode => tr_fmt!("The postcode suggests {}", p.name),
                grid::Match::Town => tr_fmt!("The town suggests {}", p.name),
                grid::Match::Region => tr_fmt!("Most places of the postcode's region are served by {}", p.name),
            };
            ui.label(why);
            if ui.button(tr("Take it")).clicked() {
                w.operator = p.id.clone();
            }
        });
    }
    if let Some(r) = grid::rules_for(&lib, &w.country, &w.operator) {
        rules_box(ui, &r);
    }
    ui.weak(tr("The grid operator decides the network system and the service fuse: ask for them."));
}

/// The country, grid operator and site of a project (project properties).
pub fn grid_connection(ui: &mut egui::Ui, g: &mut openecraft_core::grid::Grid) {
    let lib = grid::merged(&g.profiles);
    ui.label(RichText::new(tr("Grid connection")).strong());
    egui::Grid::new("grid_connection").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
        ui.label(tr("Country"));
        let mut countries = vec![(String::new(), tr("None").to_string())];
        countries.extend(grid::countries(&lib));
        let before = g.country.clone();
        combo(ui, "grid_country", &mut g.country, &countries);
        if g.country != before {
            g.operator.clear();
        }
        ui.end_row();
        if !g.country.is_empty() {
            ui.label(tr("Grid operator"));
            let mut options = vec![(String::new(), tr("None: national rules only").to_string())];
            options.extend(grid::operators(&lib, &g.country).into_iter().map(|p| (p.id.clone(), p.name.clone())));
            combo(ui, "grid_operator", &mut g.operator, &options);
            ui.end_row();
            ui.label(tr("Site"));
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut g.site.street).hint_text(tr("Street")).desired_width(150.0));
                ui.add(egui::TextEdit::singleline(&mut g.site.postcode).hint_text(tr("Postcode")).desired_width(60.0));
                ui.add(egui::TextEdit::singleline(&mut g.site.town).hint_text(tr("Town")).desired_width(110.0));
            });
            ui.end_row();
            ui.label(tr("Module spaces to keep free"));
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut g.reserve).range(0.0..=60.0).clamp_existing_to_range(false));
                ui.label("%");
            });
            ui.end_row();
        }
    });
}

pub fn rules_box(ui: &mut egui::Ui, r: &grid::Rules) {
    ui.add_space(6.0);
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr("Rules that apply here")).strong());
            if r.verified() {
                ui.colored_label(crate::style::ok(), tr("compared with the documents"));
            } else {
                ui.colored_label(crate::style::warning(), tr("not compared with the documents"));
            }
        });
        let mountings: Vec<&str> = r.mountings().into_iter().map(grid::mounting_title).collect();
        ui.label(tr_fmt!("Meter mounting: {}", mountings.join(", ")));
        for p in r.national.iter().chain(&r.operator) {
            for d in &p.documents {
                if d.url.is_empty() {
                    ui.weak(&d.title);
                } else {
                    ui.hyperlink_to(&d.title, &d.url);
                }
            }
            for n in &p.notes {
                ui.weak(format!("- {n}"));
            }
        }
    });
}

pub fn building(ui: &mut egui::Ui, w: &mut Wizard) {
    egui::Grid::new("wizard_building").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
        ui.label(tr("Building"));
        let before = w.building;
        let options: Vec<(Building, String)> = Building::ALL.iter().map(|b| (*b, b.title().to_string())).collect();
        combo(ui, "wizard_kind", &mut w.building, &options);
        if w.building != before {
            w.units = w.building.units();
        }
        ui.end_row();
        ui.label(if w.building == Building::Commercial { tr("Commercial units") } else { tr("Dwelling units") });
        ui.add(egui::DragValue::new(&mut w.units).range(1..=24).clamp_existing_to_range(false));
        ui.end_row();
        if w.building == Building::Commercial {
            ui.label(tr("Load of the commercial unit"));
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut w.commercial_kw).range(1.0..=500.0).clamp_existing_to_range(false));
                ui.label("kW");
            });
            ui.end_row();
        }
        ui.label(tr("General supply meter"));
        ui.checkbox(&mut w.general, "");
        ui.end_row();
        let meterings: Vec<(Metering, String)> = Metering::ALL.iter().map(|m| (*m, m.title().to_string())).collect();
        ui.label(tr("Heat pump"));
        ui.horizontal(|ui| {
            combo(ui, "wizard_heat_pump", &mut w.heat_pump, &meterings);
            if w.heat_pump != Metering::None {
                ui.add(egui::DragValue::new(&mut w.heat_pump_kw).range(1.0..=40.0).clamp_existing_to_range(false));
                ui.label("kW");
            }
        });
        ui.end_row();
        ui.label(tr("Charging points"));
        ui.horizontal(|ui| {
            combo(ui, "wizard_charging", &mut w.charging, &meterings);
            if w.charging != Metering::None {
                ui.add(egui::DragValue::new(&mut w.charging_points).range(1..=10).clamp_existing_to_range(false));
                ui.label("x");
                let powers = [(11.0, "11 kW".to_string()), (22.0, "22 kW".to_string())];
                let mut kw = if w.charging_kw > 11.5 { 22.0 } else { 11.0 };
                egui::ComboBox::from_id_salt("wizard_charging_kw").selected_text(format!("{kw} kW")).show_ui(ui, |ui| {
                    for (v, t) in &powers {
                        ui.selectable_value(&mut kw, *v, t);
                    }
                });
                w.charging_kw = kw;
            }
        });
        ui.end_row();
        ui.label(tr("Photovoltaics"));
        ui.horizontal(|ui| {
            ui.add(egui::DragValue::new(&mut w.pv_kwp).range(0.0..=100.0).clamp_existing_to_range(false).speed(0.1));
            ui.label(tr("kWp"));
            if w.pv_kwp > 0.0 {
                ui.checkbox(&mut w.pv_full_feed_in, tr("Full feed-in over a meter of its own"));
            }
        });
        ui.end_row();
    });
}

pub fn makers(ui: &mut egui::Ui, w: &mut Wizard, m: &Makers, plan: &Plan) {
    ui.weak(tr("A manufacturer for each role, from the catalogs with matching parts. A role it cannot fill takes a generic part, listed in the summary."));
    egui::Grid::new("wizard_makers").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
        let list = |l: &[String]| -> Vec<(String, String)> { l.iter().map(|x| (x.clone(), x.clone())).collect() };
        ui.label(tr("Cabinet system"));
        combo(ui, "wizard_maker_cabinet", &mut w.makers.cabinet, &list(&m.cabinet));
        ui.end_row();
        ui.label(tr("Selective main circuit breakers"));
        combo(ui, "wizard_maker_sls", &mut w.makers.main_breaker, &list(&m.main_breaker));
        ui.end_row();
        ui.label(tr("Circuit breakers and RCDs"));
        combo(ui, "wizard_maker_protection", &mut w.makers.protection, &list(&m.protection));
        ui.end_row();
        ui.label(tr("Surge arrester"));
        combo(ui, "wizard_maker_surge", &mut w.makers.surge, &list(&m.surge));
        ui.end_row();
    });
    if !plan.generic.is_empty() {
        ui.colored_label(crate::style::warning(), tr_fmt!("Generic parts: {}", plan.generic.join(", ")));
    }
}

pub fn cabinet_step(ui: &mut egui::Ui, w: &mut Wizard, plan: &Plan, parts: &[Part]) {
    egui::Grid::new("wizard_cabinet").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
        ui.label(tr("Rows"));
        combo(ui, "wizard_rows", &mut w.rows, &[(7, "7 (1100 mm)".to_string()), (9, "9 (1400 mm)".to_string())]);
        ui.end_row();
        ui.label(tr("Meter mounting"));
        let mut options = vec![(None, tr("As the grid operator prefers").to_string())];
        options.extend(MeterMounting::ALL.iter().map(|m| (Some(*m), grid::mounting_title(*m).to_string())));
        combo(ui, "wizard_mounting", &mut w.mounting, &options);
        ui.end_row();
        ui.label(tr("Selective main circuit breakers"));
        let mut options = vec![(0.0, tr("As the grid operator expects").to_string())];
        options.extend([35.0, 50.0, 63.0].iter().map(|a| (*a, format!("{a} A"))));
        combo(ui, "wizard_sls", &mut w.main_breaker, &options);
        ui.end_row();
        ui.label(tr("Media field"));
        ui.checkbox(&mut w.media, "");
        ui.end_row();
        ui.label(tr("Surge arrester"));
        ui.checkbox(&mut w.surge, "");
        ui.end_row();
    });
    ui.add_space(6.0);
    front(ui, plan, parts);
}

/// The fronts of the cabinets with their fields.
pub fn front(ui: &mut egui::Ui, plan: &Plan, parts: &[Part]) {
    ui.horizontal_wrapped(|ui| {
        for c in &plan.cabinets {
            ui.vertical(|ui| {
                let n = c.panels.len().max(1) as f32;
                let (rect, _) = ui.allocate_exact_size(egui::vec2(60.0 * n + 8.0, 180.0), egui::Sense::hover());
                let p = ui.painter();
                let stroke = egui::Stroke::new(1.0, ui.visuals().text_color());
                p.rect_stroke(rect, 2.0, stroke, egui::StrokeKind::Inside);
                for (k, number) in c.panels.iter().enumerate() {
                    let r = egui::Rect::from_min_size(rect.min + egui::vec2(4.0 + 60.0 * k as f32, 4.0), egui::vec2(56.0, 172.0));
                    let data = parts.iter().find(|p| &p.number == number).and_then(cabinet::panel);
                    let (text, fill) = match data.as_ref().map(|d| d.role) {
                        Some(PanelRole::Meter) => (tr_fmt!("{} meter places", data.as_ref().map_or(0, |d| d.meter_places)), ui.visuals().selection.bg_fill.gamma_multiply(0.5)),
                        Some(PanelRole::Distribution) if data.as_ref().is_some_and(|d| d.apz) => (tr("APZ, distribution").to_string(), ui.visuals().faint_bg_color),
                        Some(PanelRole::Distribution) => (tr("Distribution").to_string(), ui.visuals().faint_bg_color),
                        Some(PanelRole::Media) => (tr("Media").to_string(), ui.visuals().extreme_bg_color),
                        _ => (String::new(), ui.visuals().extreme_bg_color),
                    };
                    p.rect_filled(r, 2.0, fill);
                    p.rect_stroke(r, 2.0, egui::Stroke::new(0.5, ui.visuals().weak_text_color()), egui::StrokeKind::Inside);
                    let galley = p.layout(text, egui::FontId::proportional(10.0), ui.visuals().text_color(), r.width() - 6.0);
                    p.galley(r.center() - galley.size() / 2.0, galley, ui.visuals().text_color());
                }
                let part = parts.iter().find(|p| p.number == c.part);
                ui.weak(part.map(|p| format!("{} {}", p.manufacturer, p.type_number)).unwrap_or_else(|| c.part.clone()));
            });
        }
    });
}

pub fn circuits(ui: &mut egui::Ui, w: &mut Wizard, plan: &Plan) {
    egui::Grid::new("wizard_circuits").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
        ui.label(tr("Single-phase circuits of a unit"));
        ui.add(egui::DragValue::new(&mut w.circuits).range(4..=30).clamp_existing_to_range(false));
        ui.end_row();
        ui.label(tr("Module spaces to keep free"));
        ui.horizontal(|ui| {
            ui.add(egui::DragValue::new(&mut w.reserve).range(0.0..=60.0).clamp_existing_to_range(false));
            ui.label("%");
        });
        ui.end_row();
    });
    ui.add_space(6.0);
    let circuits: usize = plan.meters.iter().map(|m| m.circuits.len()).sum();
    ui.label(tr_fmt!("{} circuits, {} of {} module spaces, {} % free", circuits, plan.modules, plan.module_spaces, plan.free().round()));
    for m in &plan.meters {
        ui.weak(tr_fmt!("{}: {} circuits behind {} residual current devices", m.title, m.circuits.len(), m.rcds.len()));
    }
}

pub fn summary(ui: &mut egui::Ui, w: &mut Wizard, plan: &Plan) {
    responsibility(ui);
    egui::Grid::new("wizard_summary").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
        ui.label(tr("Project name"));
        ui.add(egui::TextEdit::singleline(&mut w.name).hint_text(w.site.street.clone()).desired_width(260.0));
        ui.end_row();
    });
    ui.add_space(6.0);
    for m in &plan.meters {
        let breaker = if m.transformer { tr("transformer-rated").to_string() } else { format!("E {} A {}", m.main_breaker, m.main_breaker_part) };
        ui.label(format!("{}: {}, {}", m.title, grid::mounting_title(m.mounting), breaker));
    }
    if let Some(r) = &plan.rules {
        ui.label(tr_fmt!("Checked against: {}", r.name()));
    }
    for n in &plan.notes {
        ui.colored_label(crate::style::warning(), n);
    }
}
