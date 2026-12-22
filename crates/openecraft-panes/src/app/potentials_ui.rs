//! Potentials window: potential definitions with wire colour and cross-section, the
//! default of nets without a defined potential, the wire colour codes of the project,
//! presets. Fields of the wire properties that fall back to these automatic values.

use openecraft_ui::icons::{self, Icon};
use openecraft_i18n::{tr, tr_fmt};
use crate::session::Session;
use super::{edit_copy, keep_refusal, show_refusal, stale_list};
use openecraft_core::engine::{FieldValue, Op, TypedOp};
use openecraft_core::potentials::{self, ColorCode, ConnectionClass, Palette, PotentialDef, PotentialKind, Preset, Source, WireProps};
use egui::{Color32, RichText};
use std::collections::HashMap;

/// Small colour swatch of a colour code, two halves for two colours (nothing for unknown codes).
pub fn swatch(ui: &mut egui::Ui, palette: Palette, code: &str) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
    let rgb = |[r, g, b]: [u8; 3]| Color32::from_rgb(r, g, b);
    let parts = palette.parts(code);
    let Some(&first) = parts.first() else { return };
    ui.painter().rect_filled(rect, 2.0, rgb(first));
    if let Some(&second) = parts.get(1) {
        let half = egui::Rect::from_min_max(rect.center_top(), rect.right_bottom());
        ui.painter().rect_filled(half, 0.0, rgb(second));
    }
    ui.painter().rect_stroke(rect, 2.0, egui::Stroke::new(1.0, ui.visuals().weak_text_color()), egui::StrokeKind::Inside);
}

/// Colour code field with a menu of the codes of IEC 60757 and of the project; `auto` is
/// the colour used while the field is empty.
pub fn color_field(ui: &mut egui::Ui, palette: Palette, value: &mut String, auto: &str, hint: &str, width: f32) {
    swatch(ui, palette, if value.is_empty() { auto } else { value });
    let resp = ui.add(egui::TextEdit::singleline(value).hint_text(hint).desired_width(width));
    if value.is_empty() && !hint.is_empty() {
        resp.on_hover_text(hint);
    }
    let r = icons::button(ui, Icon::ChevronDown, tr("Colour codes"));
    egui::Popup::menu(&r).show(|ui| {
        for (code, name, _) in palette.codes() {
            ui.horizontal(|ui| {
                swatch(ui, palette, &code);
                if ui.button(format!("{code}  {name}")).clicked() {
                    *value = code.clone();
                    ui.close();
                }
            });
        }
    });
}

/// Colour and cross-section fields of the wire properties: empty fields show the
/// automatic value; ⟲ removes a manual value.
pub fn wire_fields(ui: &mut egui::Ui, palette: Palette, color: &mut String, cross_section: &mut String, auto: &WireProps) {
    let hint = |value: &str, source: &Source, fallback: &str| {
        let h = WireProps::hint(value, source);
        if h.is_empty() { fallback.to_string() } else { h }
    };
    ui.label(tr("Colour"));
    ui.horizontal(|ui| {
        let h = hint(&auto.color, &auto.color_source, tr("e.g. BU, BK, GNYE"));
        color_field(ui, palette, color, &auto.color, &h, 120.0);
        if ui.add_enabled_ui(!color.is_empty(), |ui| icons::button(ui, Icon::Undo, tr("Automatic (from the potential definition)"))).inner.clicked() {
            color.clear();
        }
    });
    ui.end_row();
    ui.label(tr("Cross-section"));
    ui.horizontal(|ui| {
        ui.add_space(16.0);
        let h = hint(&auto.cross_section, &auto.cross_section_source, tr("e.g. 1.5 mm²"));
        let resp = ui.add(egui::TextEdit::singleline(cross_section).hint_text(h.as_str()).desired_width(120.0));
        if cross_section.is_empty() {
            resp.on_hover_text(h);
        }
        if ui.add_enabled_ui(!cross_section.is_empty(), |ui| icons::button(ui, Icon::Undo, tr("Automatic (from the potential definition)"))).inner
            .clicked()
        {
            cross_section.clear();
        }
    });
    ui.end_row();
}

/// Connection class field of the wire properties: a menu of the classes of the project and
/// none; a class the project lacks is shown as it is.
pub fn class_field(ui: &mut egui::Ui, value: &mut String, classes: &[ConnectionClass]) {
    ui.label(tr("Connection class"));
    let shown = if value.is_empty() { tr("(none)").to_string() } else { value.clone() };
    egui::ComboBox::from_id_salt("connection_class").selected_text(shown).show_ui(ui, |ui| {
        if ui.selectable_label(value.is_empty(), tr("(none)")).clicked() {
            value.clear();
        }
        for c in classes {
            let r = ui.selectable_label(*value == c.name, &c.name);
            if r.on_hover_text(class_values(c)).clicked() {
                value.clone_from(&c.name);
            }
        }
    })
    .response
    .on_hover_text(tr("Colour, cross-section and wire type where the wire has none (Connections › Connection classes)"));
    ui.end_row();
}

/// The values of a class as one line: `BU  0.75 mm²  H07V-K`.
fn class_values(c: &ConnectionClass) -> String {
    [&c.color, &c.cross_section, &c.wire_type].into_iter().filter(|v| !v.is_empty()).map(String::as_str).collect::<Vec<_>>().join("  ")
}

/// The fields the pane edits.
pub struct Draft {
    pub potentials: Vec<PotentialDef>,
    pub wire_colors: bool,
    pub wire_defaults: potentials::WireDefaults,
}

/// Where the pane keeps the reason of a refused click.
pub const ERROR_KEY: &str = "potentials_error";

/// A click of the pane that changes the list: one undo step each.
pub enum Step {
    /// A new potential, named after the number of the potentials.
    Add,
    /// Removes the potential of the row and the name; refused when the row holds another name now.
    Remove(usize, String),
    /// Replaces the definitions by a preset.
    Preset(Preset),
    /// A new wire colour code of the project.
    AddCode,
    /// Removes the colour code of the row and the code; refused when the row holds another code
    /// now or wires or potentials use it.
    RemoveCode(usize, String),
}

/// The colour of a new colour code: light blue.
pub const NEW_CODE_RGB: [u8; 3] = [90, 170, 230];

/// Draws the pane; true when the potential overview report is asked for. The fields edit a copy that
/// becomes an edit of the session while it is typed (one undo step when the typing ends); the clicks that
/// change the list are steps of their own, a refused one shows its reason on top of the pane.
pub fn potentials_pane(session: &mut Session, ui: &mut egui::Ui) -> bool {
    show_refusal(ui, ERROR_KEY);
    let mut wires: HashMap<&str, usize> = HashMap::new();
    for net in session.analysis.netlist.nets.iter().filter(|n| n.named) {
        *wires.entry(net.name.as_str()).or_default() += net.wires.len();
    }
    let mut steps = Vec::new();
    let mut overview = false;
    let mut prj = Draft { potentials: session.prj.potentials.clone(), wire_colors: session.prj.wire_colors, wire_defaults: session.prj.wire_defaults.clone() };
    let own = prj.wire_defaults.colors.clone();
    let palette = Palette::new(&own);
    let uses: Vec<usize> = own.iter().map(|c| potentials::color_code_uses(&session.prj, &c.code)).collect();
    ui.scope(|ui| {
        openecraft_ui::ui_kit::toolbar(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if icons::text_button(ui, Icon::Plus, tr("New potential")).clicked() {
                    steps.push(Step::Add);
                }
                ui.menu_button(tr("Load preset"), |ui| {
                    for p in Preset::ALL {
                        if ui.button(p.title()).clicked() {
                            steps.push(Step::Preset(p));
                            ui.close();
                        }
                    }
                });
                if icons::text_button(ui, Icon::Report, tr("Potential overview")).clicked() {
                    overview = true;
                }
                ui.separator();
                ui.checkbox(&mut prj.wire_colors, tr("Wire colours"))
                    .on_hover_text(tr("Draw wires in their colour (also in PDF and SVG); saved with the project"));
            });
            ui.weak(tr("Wires without their own colour or cross-section take them from the potential of their connection; cable cores keep the values of the cable."));
        });
        egui::ScrollArea::vertical().id_salt("potentials_pane").auto_shrink([false, false]).show(ui, |ui| {
            openecraft_ui::ui_kit::card(ui, |ui| {
                egui::ScrollArea::horizontal().id_salt("potentials_scroll").auto_shrink([false, true]).show(ui, |ui| {
                    egui::Grid::new("potentials").striped(true).num_columns(8).spacing([10.0, 4.0]).show(ui, |ui| {
                        for h in [tr("Potential"), tr("Type"), tr("Voltage"), tr("Colour"), tr("Cross-section"), tr("Description"), tr("Wires"), ""] {
                            ui.label(RichText::new(h).strong());
                        }
                        ui.end_row();
                        for (i, d) in prj.potentials.iter_mut().enumerate() {
                            ui.add(egui::TextEdit::singleline(&mut d.name).desired_width(70.0));
                            egui::ComboBox::from_id_salt(("potkind", i)).selected_text(d.kind.title()).show_ui(ui, |ui| {
                                for k in PotentialKind::ALL {
                                    ui.selectable_value(&mut d.kind, k, k.title());
                                }
                            });
                            ui.add(egui::TextEdit::singleline(&mut d.voltage).hint_text(tr("e.g. 400 V AC")).desired_width(110.0));
                            ui.horizontal(|ui| color_field(ui, palette, &mut d.color, "", "", 60.0));
                            ui.add(egui::TextEdit::singleline(&mut d.cross_section).hint_text(tr("e.g. 1.5 mm²")).desired_width(80.0));
                            ui.add(openecraft_ui::ui_kit::text_field(ui, &mut d.description, 180.0));
                            ui.label(wires.get(d.name.as_str()).copied().unwrap_or(0).to_string());
                            if icons::button(ui, Icon::Delete, tr("Delete")).clicked() {
                                steps.push(Step::Remove(i, d.name.clone()));
                            }
                            ui.end_row();
                        }
                    });
                });
            });
            ui.add_space(6.0);
            openecraft_ui::ui_kit::card(ui, |ui| {
                openecraft_ui::ui_kit::card_header(ui, tr("Connections without a defined potential"));
                ui.horizontal_wrapped(|ui| {
                    ui.label(tr("Colour"));
                    color_field(ui, palette, &mut prj.wire_defaults.color, "", "", 60.0);
                    ui.label(tr("Cross-section"));
                    ui.add(egui::TextEdit::singleline(&mut prj.wire_defaults.cross_section).hint_text(tr("e.g. 1.5 mm²")).desired_width(80.0));
                });
            });
            ui.add_space(6.0);
            openecraft_ui::ui_kit::card(ui, |ui| {
                openecraft_ui::ui_kit::card_header_with(ui, tr("Colour codes of the project"), |ui| {
                    if icons::text_button(ui, Icon::Plus, tr("New colour code")).clicked() {
                        steps.push(Step::AddCode);
                    }
                });
                ui.weak(tr("Beside those of IEC 60757, e.g. LBU light blue and DBU dark blue; accepted wherever a wire colour is."));
                egui::ScrollArea::horizontal().id_salt("color_codes").auto_shrink([false, true]).show(ui, |ui| {
                    egui::Grid::new("color_codes").striped(true).num_columns(5).spacing([10.0, 4.0]).show(ui, |ui| {
                        for h in [tr("Code"), tr("Name"), tr("Colour"), tr("Used"), ""] {
                            ui.label(RichText::new(h).strong());
                        }
                        ui.end_row();
                        let height = ui.spacing().interact_size.y;
                        for (i, c) in prj.wire_defaults.colors.iter_mut().enumerate() {
                            ui.add_sized([60.0, height], egui::TextEdit::singleline(&mut c.code).hint_text(tr("e.g. LBU")));
                            ui.add_sized([140.0, height], egui::TextEdit::singleline(&mut c.name).hint_text(tr("e.g. light blue")));
                            ui.color_edit_button_srgb(&mut c.rgb);
                            match potentials::own_color_code(&c.code) {
                                _ if c.code.trim().is_empty() => ui.label(""),
                                Err(e) => ui.colored_label(ui.visuals().error_fg_color, e),
                                Ok(_) => ui.label(tr_fmt!("used {} times", uses.get(i).copied().unwrap_or(0))),
                            };
                            if icons::button(ui, Icon::Delete, tr("Delete")).clicked() {
                                steps.push(Step::RemoveCode(i, c.code.clone()));
                            }
                            ui.end_row();
                        }
                    });
                });
            });
        });
    });
    let writes = session.prj.writes();
    let mut error = open_potentials(session, prj).err();
    let acted = !steps.is_empty() || session.prj.writes() != writes;
    for step in steps {
        if let Err(e) = potentials_step(session, step) {
            error = Some(e);
        }
    }
    keep_refusal(ui.ctx(), ERROR_KEY, error, acted);
    overview
}

/// The fields `after` instead of the project's, as an edit that stays open while the user types: one undo step at
/// the commit after the gesture.
pub fn open_potentials(session: &mut Session, after: Draft) -> Result<(), String> {
    let prj = &session.prj;
    let mut ops = Vec::new();
    if after.potentials != prj.potentials {
        ops.push(TypedOp::set_field(FieldValue::potentials(prj.potentials.clone()), FieldValue::potentials(after.potentials)));
    }
    if after.wire_colors != prj.wire_colors {
        ops.push(TypedOp::set_field(FieldValue::wire_colors(prj.wire_colors), FieldValue::wire_colors(after.wire_colors)));
    }
    if after.wire_defaults != prj.wire_defaults {
        ops.push(TypedOp::set_field(FieldValue::wire_defaults(prj.wire_defaults.clone()), FieldValue::wire_defaults(after.wire_defaults)));
    }
    if ops.is_empty() {
        return Ok(());
    }
    session.apply_ops(ops.into_iter().map(Op::Typed).collect()).map_err(|e| e.to_string())
}

/// Runs the click `step` as one undo step (an edit still open is committed first); a refused one changes nothing.
pub fn potentials_step(session: &mut Session, step: Step) -> Result<(), String> {
    edit_copy(session, "edit_potentials", |prj| {
        match step {
            Step::Add => {
                let name = format!("P{}", prj.potentials.len() + 1);
                prj.potentials.push(PotentialDef { name, ..Default::default() });
            }
            Step::Remove(i, name) => {
                if prj.potentials.get(i).is_none_or(|d| d.name != name) {
                    return Err(stale_list().to_string());
                }
                prj.potentials.remove(i);
            }
            Step::Preset(preset) => prj.apply_preset(preset),
            Step::AddCode => prj.wire_defaults.colors.push(ColorCode { rgb: NEW_CODE_RGB, ..Default::default() }),
            Step::RemoveCode(i, code) => {
                if prj.wire_defaults.colors.get(i).is_none_or(|c| c.code != code) {
                    return Err(stale_list().to_string());
                }
                let uses = if code.trim().is_empty() { 0 } else { potentials::color_code_uses(prj, &code) };
                if uses > 0 {
                    return Err(tr_fmt!("Wire colour code {} is used {} times (wires, potentials, wire default)", potentials::normalize_color(&code), uses));
                }
                prj.wire_defaults.colors.remove(i);
            }
        }
        Ok(())
    })
}
