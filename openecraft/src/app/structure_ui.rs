use openecraft_ui::icons::{self, Icon};
use openecraft_i18n::{tr, tr_fmt};
use super::App;
use crate::io::Purpose;
use openecraft_core::letter_codes::{self, LetterScheme};
use openecraft_core::structure::{self, Aspect, PageAspectKind, PAGE_ASPECTS, TEMPLATES};
use egui::RichText;
use std::collections::HashMap;
pub(crate) use openecraft_panes::app::structure_ui::*;

impl App {
    #[allow(clippy::too_many_lines)]
    pub(super) fn structure_pane(&mut self, ui: &mut egui::Ui) {
        let ctx = &ui.ctx().clone();
        let mut action = None;
        let rows = structure::overview(&self.session.prj);
        let schemes: Vec<LetterScheme> = self.plugins.letter_schemes().cloned().collect();
        // From the analysis, which the check keeps up to date (not recomputed every frame).
        let not_fitting = self.session.analysis.issues.iter().filter(|i| i.check == "letter_codes").count();
        let codes = structure::code_overview(&self.session.prj);
        let letter_rows = letter_codes::code_rows(&self.session.prj);
        let st = &mut self.structure_ui;
        // Typing edits the copy (an open edit, see `open_structures`), the clicks become steps.
        let mut structures = self.session.prj.structures.clone();
        let structures = &mut structures;
        ui.scope(|ui| {
            egui::ScrollArea::vertical().id_salt("structure_pane").auto_shrink([false, false]).show(ui, |ui| {
                openecraft_ui::ui_kit::card(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(tr("Template"));
                        egui::ComboBox::from_id_salt("structure_template").selected_text(tr(TEMPLATES[st.template].name)).show_ui(ui, |ui| {
                            for (i, t) in TEMPLATES.iter().enumerate() {
                                ui.selectable_value(&mut st.template, i, tr(t.name));
                            }
                        });
                        if ui.button(tr("Apply template")).on_hover_text(tr("Sets the aspects of the pages and adds the template's identifiers")).clicked() {
                            action = Some(Action::Edit(Step::Template(st.template)));
                        }
                        ui.separator();
                        if ui.button(tr("Load template…")).clicked() {
                            action = Some(Action::LoadTemplate);
                        }
                        if ui.button(tr("Save as template…")).on_hover_text(tr("Aspects, identifiers and work areas as a file for other projects")).clicked() {
                            action = Some(Action::SaveTemplate);
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.label(tr("Aspects of the pages"));
                        let mut aspects = structures.page_aspects();
                        let mut changed = false;
                        for a in Aspect::ALL {
                            let mut on = aspects.contains(&a);
                            if ui.checkbox(&mut on, format!("{} {}", a.title(), a.prefix())).changed() {
                                changed = true;
                                if on {
                                    aspects.push(a);
                                } else {
                                    aspects.retain(|x| *x != a);
                                }
                            }
                        }
                        if changed {
                            aspects.sort();
                            action = Some(Action::Edit(Step::Aspects(aspects)));
                        }
                        for kind in PAGE_ASPECTS {
                            let mut on = structures.page_aspect(kind.key).is_some();
                            if ui.checkbox(&mut on, format!("{} {}", kind.title(), kind.prefix)).on_hover_text(tr("Part of the page designation only (=A1+CAB1&EFS/3): devices do not inherit it. Switching it off removes its codes")).changed() {
                                action = Some(Action::Edit(Step::PageAspect(kind, on)));
                            }
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.label(tr("Letter codes"));
                        let current = structures.letters.as_ref().map(letter_codes::resolve);
                        let shown = current.as_ref().map_or_else(|| tr("Letters of the symbols (not checked)").to_string(), letter_codes::title);
                        egui::ComboBox::from_id_salt("letter_scheme").selected_text(shown).width(260.0).show_ui(ui, |ui| {
                            if ui.selectable_label(current.is_none(), tr("Letters of the symbols (not checked)")).clicked() && current.is_some() {
                                action = Some(Action::Edit(Step::Letters(None)));
                            }
                            if let Some(c) = current.as_ref().filter(|c| !schemes.iter().any(|s| s.name == c.name)) {
                                ui.selectable_label(true, letter_codes::title(c)).on_hover_text(letter_codes::description(c));
                            }
                            for s in &schemes {
                                let on = current.as_ref().is_some_and(|c| c.name == s.name);
                                if ui.selectable_label(on, letter_codes::title(s)).on_hover_text(letter_codes::description(s)).clicked() && !on {
                                    action = Some(Action::Edit(Step::Letters(Some(s.clone()))));
                                }
                            }
                        })
                        .response
                        .on_hover_text(tr("New devices get the letters of the scheme; the check compares the tags with it"));
                        if let Some(c) = &current {
                            if not_fitting > 0 {
                                ui.colored_label(crate::style::lock(), tr_fmt!("{} devices do not fit", not_fitting));
                                if icons::text_button(ui, Icon::Renumber, tr("Rename devices")).on_hover_text(tr("Gives the devices whose letters do not fit the code of their class (all their functions); a tag that is taken gets the next number")).clicked() {
                                    action = Some(Action::Edit(Step::ConvertLetters(c.clone())));
                                }
                            } else {
                                ui.weak(tr("All devices fit"));
                            }
                        }
                    });
                    letter_code_table(ui, st, &letter_rows, &mut action);
                });
                ui.add_space(6.0);

                openecraft_ui::ui_kit::card(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        openecraft_ui::ui_kit::card_header(ui, tr("Identifiers"));
                        ui.add(egui::TextEdit::singleline(&mut st.filter).hint_text(tr("Filter…")).desired_width(120.0));
                        if ui.button(tr("Define all used")).on_hover_text(tr("Adds the identifiers used on pages and in device tags")).clicked() {
                            action = Some(Action::Edit(Step::DefineUsed));
                        }
                        if ui.button(tr("Remove unused")).on_hover_text(tr("Removes the definitions no page or device uses")).clicked() {
                            action = Some(Action::Edit(Step::RemoveUnused));
                        }
                    });
                    let f = st.filter.to_lowercase();
                    egui::ScrollArea::both().id_salt("structure_ids").max_height(260.0).auto_shrink([false, true]).show(ui, |ui| {
                        egui::Grid::new("structure_grid").num_columns(5).striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
                            ui.strong(tr("Identifier"));
                            ui.strong(tr("Description"));
                            ui.strong(tr("Pages"));
                            ui.strong(tr("Devices"));
                            ui.label("");
                            ui.end_row();
                            // The identifiers as a tree of their levels (A1 › .P2); a filter lists the matches flat.
                            let tree = structure::tree_rows(&rows);
                            // The identifiers of each level in their order, for moving one among them.
                            let parent = |a: Aspect, id: &str| structure::levels(a, id).into_iter().rev().nth(1);
                            let mut siblings: HashMap<(Aspect, Option<String>), Vec<&String>> = HashMap::new();
                            for (_, a, id, _) in &tree {
                                siblings.entry((*a, parent(*a, id))).or_default().push(id);
                            }
                            let mut hidden: Option<(Aspect, usize)> = None;
                            for (i, (depth, aspect, id, own)) in tree.iter().enumerate() {
                                let (aspect, depth) = (*aspect, *depth);
                                let r = own.map(|k| &rows[k]);
                                let ident = aspect.format(id);
                                if !f.is_empty() {
                                    let desc = r.map_or("", |r| r.description.as_str());
                                    if !ident.to_lowercase().contains(&f) && !desc.to_lowercase().contains(&f) {
                                        continue;
                                    }
                                } else {
                                    if let Some((a, d)) = hidden {
                                        if a == aspect && depth > d {
                                            continue;
                                        }
                                        hidden = None;
                                    }
                                    if st.collapsed.contains(&(aspect, id.clone())) {
                                        hidden = Some((aspect, depth));
                                    }
                                }
                                let children = f.is_empty() && tree.get(i + 1).is_some_and(|n| n.1 == aspect && n.0 > depth);
                                let depth = if f.is_empty() { depth } else { 0 };
                                match &mut st.renaming {
                                    Some((a, old, new)) if *a == aspect && old == id => {
                                        ui.horizontal(|ui| {
                                            ui.label(aspect.prefix());
                                            ui.add(egui::TextEdit::singleline(new).desired_width(90.0));
                                        });
                                    }
                                    _ => {
                                        ui.horizontal(|ui| {
                                            ui.add_space(depth as f32 * 14.0);
                                            let key = (aspect, id.clone());
                                            let closed = st.collapsed.contains(&key);
                                            if children {
                                                let (icon, tip) = if closed { (Icon::ChevronRight, tr("Show the levels below")) } else { (Icon::ChevronDown, tr("Hide the levels below")) };
                                                if icons::button(ui, icon, tip).clicked() {
                                                    if closed {
                                                        st.collapsed.remove(&key);
                                                    } else {
                                                        st.collapsed.insert(key);
                                                    }
                                                }
                                            } else if f.is_empty() {
                                                // In line with the identifiers that have a chevron.
                                                ui.add_space(ui.spacing().interact_size.y + ui.spacing().item_spacing.x);
                                            }
                                            let levels = structure::levels(aspect, id);
                                            let text = match levels.iter().rev().nth(1).filter(|_| depth > 0) {
                                                Some(above) => id[above.len()..].to_string(),
                                                None => ident.clone(),
                                            };
                                            ui.label(RichText::new(text).monospace().strong()).on_hover_text(format!("{ident}  {}", aspect.title()));
                                        });
                                    }
                                }
                                match structures.segments.iter_mut().find(|e| e.defined && e.aspect == aspect && e.identifier == *id) {
                                    Some(e) => {
                                        ui.add(egui::TextEdit::singleline(&mut e.description).min_size(egui::vec2(220.0, 0.0)));
                                    }
                                    None => {
                                        ui.colored_label(crate::style::lock(), tr("not defined"));
                                    }
                                }
                                ui.label(r.map(|r| r.pages.to_string()).unwrap_or_default());
                                ui.label(r.map(|r| r.devices.to_string()).unwrap_or_default());
                                ui.horizontal(|ui| {
                                    let renaming = st.renaming.as_ref().is_some_and(|(a, old, _)| *a == aspect && old == id);
                                    if renaming {
                                        if ui.button(tr("Rename")).on_hover_text(tr("Renames the identifier and the levels below it on all pages and in all device tags")).clicked() {
                                            if let Some((a, old, new)) = st.renaming.take() {
                                                action = Some(Action::Edit(Step::Rename(a, old, new)));
                                            }
                                        }
                                        if icons::button(ui, Icon::Close, tr("Cancel")).clicked() {
                                            st.renaming = None;
                                        }
                                    } else {
                                        if icons::button(ui, Icon::Markup, tr("Rename in the whole project")).clicked() {
                                            st.renaming = Some((aspect, id.clone(), id.clone()));
                                        }
                                        let level = siblings.get(&(aspect, parent(aspect, id))).map_or(&[][..], Vec::as_slice);
                                        let at = level.iter().position(|s| *s == id).unwrap_or(0);
                                        // Among the rows of the level, which a filter hides.
                                        let movable = f.is_empty() && structures.segment(aspect, id).is_some();
                                        if ui.add_enabled_ui(movable && at > 0, |ui| icons::button(ui, Icon::ChevronUp, tr("Move up"))).inner.clicked() {
                                            action = Some(Action::Edit(Step::Move(aspect, id.clone(), Some(level[at - 1].clone()))));
                                        }
                                        if ui.add_enabled_ui(movable && at + 1 < level.len(), |ui| icons::button(ui, Icon::ChevronDown, tr("Move down"))).inner.clicked() {
                                            action = Some(Action::Edit(Step::Move(aspect, id.clone(), level.get(at + 2).map(|s| s.to_string()))));
                                        }
                                        if structures.entry(aspect, id).is_none() {
                                            if icons::button(ui, Icon::Plus, tr("Define")).clicked() {
                                                action = Some(Action::Edit(Step::Define(aspect, id.clone(), String::new())));
                                            }
                                        } else if icons::button(ui, Icon::Delete, tr("Remove the definition (pages and devices keep the identifier)")).clicked() {
                                            action = Some(Action::Edit(Step::Remove(aspect, id.clone())));
                                        }
                                    }
                                });
                                ui.end_row();
                            }
                        });
                    });
                    ui.horizontal_wrapped(|ui| {
                        egui::ComboBox::from_id_salt("structure_new_aspect").selected_text(st.new_aspect.title()).show_ui(ui, |ui| {
                            for a in Aspect::ALL {
                                ui.selectable_value(&mut st.new_aspect, a, format!("{} {}", a.prefix(), a.title()));
                            }
                        });
                        ui.add(egui::TextEdit::singleline(&mut st.new_id).hint_text(tr("Identifier")).desired_width(90.0));
                        ui.add(egui::TextEdit::singleline(&mut st.new_description).hint_text(tr("Description")).desired_width(200.0));
                        let checked = structure::check_identifier(st.new_aspect, &st.new_id);
                        let id = checked.clone().unwrap_or_default();
                        let free = !id.is_empty() && structures.entry(st.new_aspect, &id).is_none();
                        if let Err(e) = &checked {
                            ui.colored_label(crate::style::error(), e);
                        }
                        if ui.add_enabled_ui(free, |ui| icons::text_button(ui, Icon::Plus, tr("Add"))).inner.clicked() {
                            action = Some(Action::Edit(Step::Define(st.new_aspect, id, st.new_description.clone())));
                            st.new_id.clear();
                            st.new_description.clear();
                        }
                    });
                    if structures.entries().next().is_some() {
                        ui.weak(tr("Identifiers in use that are not defined are reported by the check."));
                    }
                });
                ui.add_space(6.0);
                let kinds: Vec<&'static PageAspectKind> = PAGE_ASPECTS.iter().filter(|k| structures.page_aspect(k.key).is_some() || codes.iter().any(|u| u.kind == *k)).collect();
                for kind in kinds {
                    openecraft_ui::ui_kit::card(ui, |ui| {
                        code_list(ui, st, structures, kind, &codes, &mut action);
                    });
                    ui.add_space(6.0);
                }
                openecraft_ui::ui_kit::card(ui, |ui| {
                    page_tree_settings(ui, structures, &mut action);
                });
                ui.add_space(6.0);

                openecraft_ui::ui_kit::card(ui, |ui| {
                    openecraft_ui::ui_kit::card_header(ui, tr("Work areas"));
                    ui.weak(tr("A work area limits the pages and devices in the navigator to a part of the project. Filters: empty = any, * = any characters; A1 also covers A1.2."));
                    egui::ScrollArea::horizontal().id_salt("work_areas_scroll").auto_shrink([false, true]).show(ui, |ui| {
                        egui::Grid::new("work_areas").num_columns(Aspect::ALL.len() + 2).striped(true).show(ui, |ui| {
                            ui.strong(tr("Name"));
                            for a in Aspect::ALL {
                                ui.strong(format!("{} {}", a.title(), a.prefix()));
                            }
                            ui.label("");
                            ui.end_row();
                            for (i, w) in structures.work_areas.iter_mut().enumerate() {
                                ui.add(openecraft_ui::ui_kit::text_field(ui, &mut w.name, 120.0));
                                for a in Aspect::ALL {
                                    ui.add(egui::TextEdit::singleline(w.filter.get_mut(a)).desired_width(80.0));
                                }
                                if icons::button(ui, Icon::Delete, tr("Delete")).clicked() {
                                    action = Some(Action::Edit(Step::DeleteWorkArea(i, w.name.clone())));
                                }
                                ui.end_row();
                            }
                        });
                    });
                    if icons::text_button(ui, Icon::Plus, tr("Work area")).clicked() {
                        action = Some(Action::Edit(Step::AddWorkArea));
                    }
                });
            });
        });
        if let Err(e) = open_structures(&mut self.session, std::mem::take(structures)) {
            self.notify_error(ctx, e);
        }
        match action {
            Some(Action::LoadTemplate) => self.io.open(ctx, Purpose::StructureTemplate),
            Some(Action::SaveTemplate) => {
                let json = self.session.prj.structures.to_json();
                self.export(ctx, "structure.json".into(), (tr("OpenECraft structure template"), "json"), json);
            }
            Some(Action::SortPages) => self.run(ctx, crate::commands::Cmd::SortPages),
            Some(Action::Edit(Step::Rename(a, old, new))) => self.rename_level(ctx, a, old, new),
            Some(Action::Edit(Step::ConvertLetters(s))) => self.convert_letter_codes(ctx, s),
            Some(Action::Edit(step)) => match structure_step(&mut self.session, &self.plugins, step) {
                Ok(Some(text)) => self.notify(ctx, text),
                Ok(None) => {}
                Err(e) => self.notify_error(ctx, e),
            },
            None => {}
        }
    }
}

impl App {
    /// Renames a level of the structure; on released pages the prompt offers the next revision, which takes the rename.
    pub(super) fn rename_level(&mut self, ctx: &egui::Context, a: Aspect, old: String, new: String) {
        openecraft_core::model::released::clear();
        match structure_step(&mut self.session, &self.plugins, Step::Rename(a, old.clone(), new.clone())) {
            Ok(text) => self.notify(ctx, text.unwrap_or_default()),
            Err(e) => {
                let asked = openecraft_core::model::released::take(&e).is_some_and(|refusal| self.ask_next_revision("rename_structure", refusal, move |prj| openecraft_core::ops::rename_level(prj, a, &old, &new).map(|_| ())));
                if !asked {
                    self.notify_error(ctx, e);
                }
            }
        }
    }

    /// Renames the devices to the letter codes of the scheme `s`; released pages are offered the next revision.
    pub(super) fn convert_letter_codes(&mut self, ctx: &egui::Context, s: LetterScheme) {
        openecraft_core::model::released::clear();
        match structure_step(&mut self.session, &self.plugins, Step::ConvertLetters(s.clone())) {
            Ok(text) => self.notify(ctx, text.unwrap_or_default()),
            Err(e) => {
                let asked = openecraft_core::model::released::take(&e).is_some_and(|refusal| self.ask_next_revision("convert_letter_codes", refusal, move |prj| letter_codes::convert(prj, &s).map(|_| ())));
                if !asked {
                    self.notify_error(ctx, e);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
