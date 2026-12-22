use openecraft_i18n::{tr, tr_fmt};
use super::App;
use super::typed_text::typed_text;
use openecraft_core::fluid::{self, LineType};
use egui::RichText;
pub(crate) use openecraft_panes::app::process_ui::*;

impl App {
    /// Properties of a wire of a fluid net (hose / pipe); they apply to the whole hose.
    pub(super) fn hose_properties(&mut self, ui: &mut egui::Ui, id: u64) {
        let Some(net) = self.session.analysis.open.net_of_wire(id).cloned() else { return };
        let (medium, size, color, length) = openecraft_core::fluid::props_of(&self.session.prj, &net);
        ui.label(RichText::new(tr_fmt!("Hose / pipe {}", net.name)).strong());
        let hoses: Vec<fluid::Hose> = fluid::hoses(&self.session.prj, &self.session.analysis.open).into_iter().filter(|h| h.net == net.name).collect();
        if !hoses.is_empty() {
            let lines: Vec<String> = hoses.iter().map(|h| format!("{} – {}", h.from, h.to)).collect();
            ui.label(RichText::new(lines.join("\n")).monospace());
        }
        if let Some(line) = fluid::fluid_nets(&self.session.prj, &self.session.analysis.open).into_iter().find(|n| n.net == net.name).map(|n| n.line) {
            ui.weak(line.title());
        }
        ui.separator();
        let number_now = openecraft_core::wirenum::number_of(&self.session.prj, &net);
        let mut number = None;
        let first = openecraft_core::wirenum::wires_of(&self.session.prj, &net).first().map(|w| (w.medium, w.cross_section.clone(), w.color.clone(), w.length));
        let (mut m, mut s, mut c, mut l) = first.clone().unwrap_or((None, String::new(), String::new(), 0.0));
        let config_now = fluid::config_of(&self.session.prj, &net);
        let mut cfg = config_now.clone();
        let defaults = self.session.prj.fluid.clone();
        egui::Grid::new("hoseprops").num_columns(2).show(ui, |ui| {
            ui.label(tr("Hose number"));
            number = typed_text(ui, "hnumber", &number_now, trimmed, tr("not numbered"), 90.0).1;
            ui.end_row();
            ui.label(tr("Type"));
            egui::ComboBox::from_id_salt("hline").selected_text(cfg.line.title()).show_ui(ui, |ui| {
                for t in LineType::ALL {
                    ui.selectable_value(&mut cfg.line, t, t.title());
                }
            });
            ui.end_row();
            ui.label(tr("Medium"));
            medium_combo(ui, "hmedium", &mut m, defaults.medium);
            ui.end_row();
            ui.label(tr("Nominal size"));
            let (r, typed) = typed_text(ui, "hsize", &s, trimmed, &defaults.size, 90.0);
            r.on_hover_text(tr("Outer diameter (e.g. 8 mm) or DN"));
            s = typed.map_or(s.clone(), |t| trimmed(&t));
            ui.end_row();
            ui.label(tr("Colour"));
            c = typed_text(ui, "hcolor", &c, trimmed, &defaults.color, 90.0).1.map_or(c.clone(), |t| trimmed(&t));
            ui.end_row();
            ui.label(tr("Length"));
            ui.add(egui::DragValue::new(&mut l).speed(0.05).range(0.0..=1000.0).clamp_existing_to_range(false).suffix(" m"));
            ui.end_row();
            ui.label(tr("Part"));
            ui.add(openecraft_ui::ui_kit::text_field(ui, &mut cfg.part, 110.0)).on_hover_text(tr("Hose / tube / pipe, sold by the metre"));
            ui.end_row();
            ui.label(tr("Fitting at the start"));
            ui.add(egui::TextEdit::singleline(&mut cfg.fitting_a).hint_text("QS-1/8-8").desired_width(110.0));
            ui.end_row();
            ui.label(tr("Fitting at the end"));
            ui.add(egui::TextEdit::singleline(&mut cfg.fitting_b).hint_text("QS-1/8-8").desired_width(110.0));
            ui.end_row();
            ui.label(tr("Max. pressure"));
            ui.add(egui::DragValue::new(&mut cfg.pressure).speed(0.5).range(0.0..=1000.0).clamp_existing_to_range(false).suffix(" bar"));
            ui.end_row();
            ui.label(tr("Min. bend radius"));
            ui.add(egui::DragValue::new(&mut cfg.bend_radius).speed(1.0).range(0.0..=5000.0).clamp_existing_to_range(false).suffix(" mm"));
            ui.end_row();
        });
        ui.weak(tr_fmt!("Resulting: {} · {} · {} · {} m", medium.title(), size, color, format!("{length:.2}")));
        for h in &hoses {
            if let Some(r) = &h.routed {
                ui.weak(tr_fmt!("Routed in {}: {} m, {} bends", r.enclosure, format!("{:.2}", r.length), r.bends));
            }
        }
        let props = (first != Some((m, s.clone(), c.clone(), l)) || cfg != config_now).then(|| HoseProps { medium: m, size: s, color: c, length: l, hose: (!cfg.is_default()).then_some(cfg) });
        let number = number.filter(|n| n.trim() != number_now);
        if props.is_none() && number.is_none() {
            return;
        }
        // The hose and its number as one change, open while the user types or drags.
        _ = openecraft_panes::app::open_copy(&mut self.session, |prj| {
            edit_hose(prj, &net, props.as_ref(), number.as_deref());
            Ok(())
        });
    }
}

#[cfg(test)]
mod tests;
