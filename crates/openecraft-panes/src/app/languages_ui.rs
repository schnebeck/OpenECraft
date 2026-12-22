//! Project languages window: source and target languages of the project texts, the
//! translation dictionary (edit, collect, CSV for translators) and the export of the
//! documentation per language.

use openecraft_ui::icons::{self, Icon};
use openecraft_i18n::{tr, tr_fmt};
use super::edit_copy;
use crate::jobs::Job;
use crate::session::Session;
use openecraft_api::Translator;
use std::collections::BTreeMap;
use openecraft_core::engine::{FieldValue, Op, TypedOp};
use openecraft_core::translation::{self, language_name, normalize_code};
use egui::RichText;

#[derive(Default)]
pub struct LanguagesUi {
    pub open: bool,
    pub new_lang: String,
    pub filter: String,
    /// Show only lines without a translation into this language.
    pub untranslated: Option<String>,
    /// The machine translation being worked out beside the window.
    pub machine: Option<Machine>,
    /// A machine translation the command `machine_translate` asked for (Plugin commands): the target language and the
    /// name of the translator (empty: the first one). The pane starts it when it is drawn next.
    pub asked: Option<(String, String)>,
}

/// A translator working beside the window: the translations by line.
pub type MachineJob = Job<Result<BTreeMap<String, String>, String>>;

/// A machine translation being worked out beside the window.
pub struct Machine {
    /// The target language.
    pub lang: String,
    /// The source language the lines were sent in.
    pub source: String,
    pub job: MachineJob,
}

/// What the pane asks of the app after drawing.
#[derive(Default, Debug, PartialEq)]
pub struct LanguagesOut {
    /// Message about a change of the dictionary.
    pub notice: Option<String>,
    /// The dictionary as CSV to save.
    pub csv: Option<String>,
    /// Ask for a CSV file to import.
    pub import_csv: bool,
    /// Export all pages as PDF in this language.
    pub pdf: Option<String>,
    /// Reasons a click could not be done.
    pub errors: Vec<String>,
}

/// A click of the pane: one undo step each.
#[derive(Debug, PartialEq)]
pub enum Step {
    /// Adds the language (its normalised code) to the target languages.
    AddTarget(String),
    /// Removes the language from the target languages (its translations stay in the dictionary).
    RemoveTarget(String),
    /// Adds the lines of the project texts to the dictionary.
    Collect,
    /// Removes the entries of the dictionary the project no longer uses.
    RemoveUnused,
}

/// Draws the pane; `translators` are those of the plugins (the first one translates). The fields edit a copy of the languages that becomes an edit of the session that stays open while
/// the user types (shortcut: clones the dictionary every frame, upgrade when one is large); the clicks are steps run
/// after drawing.
pub fn languages_pane(session: &mut Session, st: &mut LanguagesUi, translators: &[Translator], ui: &mut egui::Ui) -> LanguagesOut {
    let (mut export_csv, mut import_csv, mut pdf, mut machine) = (false, false, None, None);
    // shortcut: the first translator only, offer a choice when plugins bring several.
    let translator = translators.first();
    let mut steps = Vec::new();
    let missing: Vec<(String, usize)> = session.prj.languages.targets.iter().map(|l| (l.clone(), translation::missing(&session.prj, l).len())).collect();
    let mut langs = session.prj.languages.clone();
    ui.scope(|ui| {
        openecraft_ui::ui_kit::toolbar(ui, |ui| {
            ui.weak(tr("Project texts (function texts, page descriptions, free texts, descriptions) are written in the source language; the dictionary translates them line by line. Reports and title blocks follow the output language."));
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Source language"));
                // What is typed is kept while the field has the focus: one letter is no code yet.
                let src_id = egui::Id::unique("languages_source_edit");
                let mut src = ui.data(|d| d.get_temp::<String>(src_id)).unwrap_or_else(|| langs.source.clone());
                let resp = ui.add(egui::TextEdit::singleline(&mut src).id(src_id).desired_width(50.0));
                if resp.has_focus() {
                    ui.data_mut(|d| d.insert_temp(src_id, src.clone()));
                } else {
                    ui.data_mut(|d| d.remove_temp::<String>(src_id));
                }
                if resp.changed() {
                    if let Some(c) = normalize_code(&src) {
                        langs.source = c;
                    }
                }
                ui.separator();
                ui.label(tr("Target languages"));
                for (l, n) in &missing {
                    let text = if *n > 0 { tr_fmt!("{} ({} open)", language_name(l), n) } else { language_name(l) };
                    ui.label(RichText::new(text).strong());
                    if let Some(t) = translator {
                        if st.machine.as_ref().is_some_and(|m| m.lang == *l) {
                            ui.spinner();
                        } else {
                            let hint = tr_fmt!("Sends the {} lines without a translation to {}; what it answers is marked as machine-made", n, openecraft_api::params::text(&t.title));
                            if ui.add_enabled(*n > 0 && st.machine.is_none(), egui::Button::new(tr("Machine translation"))).on_hover_text(hint).clicked() {
                                machine = Some(l.clone());
                            }
                        }
                    }
                    if icons::button(ui, Icon::Close, tr("Remove the language (its translations stay in the dictionary)")).clicked() {
                        steps.push(Step::RemoveTarget(l.clone()));
                    }
                }
                ui.add(egui::TextEdit::singleline(&mut st.new_lang).hint_text(tr("e.g. de, fr, it")).desired_width(90.0));
                let code = normalize_code(&st.new_lang).filter(|c| *c != langs.source && !langs.targets.contains(c));
                if ui.add_enabled_ui(code.is_some(), |ui| icons::text_button(ui, Icon::Plus, tr("Add"))).inner.on_hover_text(tr("ISO 639-1 language code")).clicked() {
                    steps.extend(code.map(Step::AddTarget));
                }
            });
            ui.horizontal_wrapped(|ui| {
                if ui.button(tr("Collect texts from the project")).on_hover_text(tr("Adds all lines of the project texts to the dictionary")).clicked() {
                    steps.push(Step::Collect);
                }
                if ui.button(tr("Remove unused entries")).clicked() {
                    steps.push(Step::RemoveUnused);
                }
                export_csv = ui.button(tr("Export CSV…")).on_hover_text(tr("Dictionary for translators: one column per language")).clicked();
                import_csv = ui.button(tr("Import CSV…")).clicked();
                ui.separator();
                for l in langs.all() {
                    if ui.button(tr_fmt!("PDF {}", l)).on_hover_text(tr_fmt!("Export all pages as PDF in {}", language_name(&l))).clicked() {
                        pdf = Some(l);
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Filter"));
                ui.add(openecraft_ui::ui_kit::text_field(ui, &mut st.filter, 200.0));
                let shown = st.untranslated.as_deref().map(language_name).unwrap_or_else(|| tr("all lines").to_string());
                egui::ComboBox::from_id_salt("untranslated").selected_text(shown).show_ui(ui, |ui| {
                    ui.selectable_value(&mut st.untranslated, None, tr("all lines"));
                    for l in &langs.targets {
                        ui.selectable_value(&mut st.untranslated, Some(l.clone()), tr_fmt!("not translated into {}", language_name(l)));
                    }
                });
            });
        });
        if langs.targets.is_empty() {
            ui.weak(tr("Add a target language to translate the project texts."));
        } else if langs.dictionary.is_empty() {
            ui.weak(tr("The dictionary is empty: collect the texts from the project."));
        }
        dictionary_grid(ui, st, &mut langs);
    });
    let mut out = LanguagesOut { import_csv, pdf, ..Default::default() };
    if let Err(error) = open_languages(session, langs) {
        out.errors.push(error);
    }
    let mut start = machine.zip(translator);
    if let Some((lang, name)) = st.asked.take() {
        match asked_translator(session, st, translators, &lang, &name) {
            Ok(asked) => start = Some(asked),
            Err(error) => out.errors.push(error),
        }
    }
    if let Some((lang, t)) = start {
        st.machine = Some(start_machine(session, t, lang, ui.ctx()));
    }
    if let Some(done) = st.machine.as_ref().and_then(|m| m.job.take()) {
        let m = st.machine.take().expect("a job was running");
        match done.and_then(|made| made).and_then(|made| machine_fill(session, &m.lang, &m.source, &made)) {
            Ok(notice) => out.notice = Some(notice),
            Err(error) => out.errors.push(error),
        }
    }
    for step in steps {
        match languages_step(session, st, step) {
            Ok(notice) => out.notice = notice.or(out.notice),
            Err(error) => out.errors.push(error),
        }
    }
    if export_csv {
        out.csv = Some(translation::to_csv(&session.prj));
    }
    out
}

/// The dictionary as a grid: a column per language, the lines the filter and the untranslated choice keep; an edit of
/// a machine translation marks it reviewed.
fn dictionary_grid(ui: &mut egui::Ui, st: &LanguagesUi, langs: &mut openecraft_core::translation::Languages) {
    let filter = st.filter.to_lowercase();
    let targets = langs.targets.clone();
    let width = ((ui.available_width() - 40.0) / (targets.len() + 1) as f32).max(120.0);
    egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
        egui::Grid::new("dictionary").striped(true).num_columns(targets.len() + 1).show(ui, |ui| {
            ui.label(RichText::new(language_name(&langs.source)).strong());
            for l in &targets {
                ui.label(RichText::new(language_name(l)).strong());
            }
            ui.end_row();
            for (line, tr_map) in langs.dictionary.iter_mut() {
                if !filter.is_empty() && !line.to_lowercase().contains(&filter) && !tr_map.values().any(|t| t.to_lowercase().contains(&filter)) {
                    continue;
                }
                if let Some(l) = &st.untranslated {
                    if tr_map.get(l).is_some_and(|t| !t.trim().is_empty()) {
                        continue;
                    }
                }
                ui.add_sized([width, 18.0], egui::Label::new(line.as_str()).truncate());
                for l in &targets {
                    let mut value = tr_map.get(l).cloned().unwrap_or_default();
                    let machine = langs.machine.get(line).is_some_and(|m| m.contains(l));
                    let mut edit = egui::TextEdit::singleline(&mut value).desired_width(width);
                    if machine {
                        edit = edit.text_color(crate::style::warning());
                    }
                    let resp = ui.add(edit);
                    let resp = if machine { resp.on_hover_text(tr("Machine translation: editing it marks it reviewed")) } else { resp };
                    if resp.changed() {
                        if machine {
                            translation::unmark(&mut langs.machine, line, l);
                        }
                        if value.is_empty() {
                            tr_map.remove(l);
                        } else {
                            tr_map.insert(l.clone(), value);
                        }
                    }
                }
                ui.end_row();
            }
        });
    });
}

/// The languages `after` instead of the project's, as an edit that stays open while the user types: one undo step at
/// the commit after the gesture.
pub fn open_languages(session: &mut Session, after: openecraft_core::translation::Languages) -> Result<(), String> {
    if after == session.prj.languages {
        return Ok(());
    }
    // Made from the project's own field: the op fits.
    let op = TypedOp::set_field(FieldValue::languages(session.prj.languages.clone()), FieldValue::languages(after));
    session.apply_ops(vec![Op::Typed(op)]).map_err(|e| e.to_string())
}

/// Starts `t` on the lines without a translation into `lang`. Only the lines leave the computer, beside the window:
/// a service may take its time.
fn start_machine(session: &Session, t: &Translator, lang: String, ctx: &egui::Context) -> Machine {
    let (lines, source, t, target) = (translation::missing(&session.prj, &lang), session.prj.languages.source.clone(), t.clone(), lang.clone());
    let asked_in = source.clone();
    Machine { lang, source: asked_in, job: Job::start(tr("Machine translation").to_string(), ctx, move || t.translate(&lines, &source, &target)) }
}

/// The target language and the translator a request of the command `machine_translate` names (empty: the first one),
/// checked like the command checks them; the pane translates only into a target language, one job at a time.
fn asked_translator<'a>(session: &Session, st: &LanguagesUi, translators: &'a [Translator], lang: &str, name: &str) -> Result<(String, &'a Translator), String> {
    let t = openecraft_api::builtin::languages::translator(translators, Some(name))?;
    let lang = normalize_code(lang).filter(|l| session.prj.languages.targets.contains(l)).ok_or_else(|| tr_fmt!("{} is not a target language of the project", lang))?;
    if st.machine.is_some() {
        return Err(tr("A machine translation is already running").to_string());
    }
    Ok((lang, t))
}

/// Fills the translations a machine `made` from `source` into `lang` as one undo step (`fill_translations`), marked as
/// machine-made, for the lines that are still without one; gives the message. Another source language or a language
/// that is no longer a target (the project changed or another one was opened meanwhile) is refused with the reason
/// and changes nothing.
pub fn machine_fill(session: &mut Session, lang: &str, source: &str, made: &BTreeMap<String, String>) -> Result<String, String> {
    let mut n = 0;
    edit_copy(session, "fill_translations", |prj| {
        if prj.languages.source != source {
            return Err(tr("The source language changed meanwhile").to_string());
        }
        if !prj.languages.targets.iter().any(|t| t == lang) {
            return Err(tr("The target languages changed meanwhile").to_string());
        }
        let open: std::collections::BTreeSet<String> = translation::missing(prj, lang).into_iter().collect();
        let made: BTreeMap<String, String> = made.iter().filter(|(line, _)| open.contains(*line)).map(|(l, t)| (l.clone(), t.clone())).collect();
        n = translation::fill(prj, lang, &made).0;
        Ok(())
    })?;
    Ok(tr_fmt!("{} machine translations into {} to review", n, language_name(lang)))
}

/// Runs the click `step` as one undo step named like the click did before (`edit_languages`, `collect_translations`,
/// `remove_unused_translations`); gives the message of a dictionary step. A language that was added or removed
/// meanwhile is refused with the reason and changes nothing; the field of a new language keeps its text then.
pub fn languages_step(session: &mut Session, st: &mut LanguagesUi, step: Step) -> Result<Option<String>, String> {
    match step {
        Step::AddTarget(code) => {
            edit_copy(session, "edit_languages", |prj| {
                if code == prj.languages.source || prj.languages.targets.contains(&code) {
                    return Err(tr("The target languages changed meanwhile").to_string());
                }
                prj.languages.targets.push(code);
                Ok(())
            })?;
            st.new_lang.clear();
            Ok(None)
        }
        Step::RemoveTarget(code) => edit_copy(session, "edit_languages", |prj| {
            if !prj.languages.targets.contains(&code) {
                return Err(tr("The target languages changed meanwhile").to_string());
            }
            prj.languages.targets.retain(|x| *x != code);
            Ok(())
        })
        .map(|()| None),
        Step::Collect => {
            let mut n = 0;
            edit_copy(session, "collect_translations", |prj| {
                n = translation::collect(prj);
                Ok(())
            })?;
            Ok(Some(tr_fmt!("{} new texts in the dictionary", n)))
        }
        Step::RemoveUnused => {
            let mut n = 0;
            edit_copy(session, "remove_unused_translations", |prj| {
                n = translation::remove_unused(prj);
                Ok(())
            })?;
            Ok(Some(tr_fmt!("{} unused entries removed", n)))
        }
    }
}

/// The text with its last line put in place of `line`, the indent kept: what a chosen suggestion makes of a field.
pub fn with_last_line(text: &str, line: &str) -> String {
    let (head, last) = text.rsplit_once('\n').map_or(("", text), |(h, l)| (h, l));
    let indent = &last[..last.len() - last.trim_start().len()];
    if text.contains('\n') { format!("{head}\n{indent}{line}") } else { format!("{indent}{line}") }
}

/// The lines of the dictionaries that match the last line of a translatable text field, in a popup under it while
/// the field has the keyboard (or the pointer is on the popup), at least two letters typed. Gives the text of the
/// field and the suggestion clicked. Only the dictionaries are read: nothing leaves the computer while typing.
pub fn suggestion_popup(field: &egui::Response, prj: &crate::session::Prj, text: &str) -> Option<(String, translation::Suggestion)> {
    let id = egui::Popup::default_response_id(field);
    let on_popup = field.ctx.read_response(id).is_some_and(|r| r.contains_pointer());
    let typed = text.rsplit('\n').next().unwrap_or_default().trim();
    if !(field.has_focus() || on_popup) || typed.chars().count() < 2 {
        return None;
    }
    let sizes = (prj.languages.dictionary.len(), translation::with_system(|d| d.len()));
    let cache = id.with("found");
    let before: Option<Found> = field.ctx.data(|d| d.get_temp(cache));
    let found = match before {
        Some(b) if b.typed == typed && b.generation == prj.generation() && b.sizes == sizes => b.found,
        before => {
            let found = found_now(prj, typed, sizes, before);
            field.ctx.data_mut(|d| d.insert_temp(cache, found.clone()));
            found.found
        }
    };
    // A line typed in full whose translations the project has all already offers nothing.
    let found: Vec<translation::Suggestion> = found
        .iter()
        .filter(|&s| s.text != typed || s.translations.keys().any(|l| prj.languages.lookup(&s.text, l).is_none()))
        .cloned()
        .collect();
    if found.is_empty() {
        return None;
    }
    let mut chosen = None;
    egui::Popup::from_response(field).id(id).open(true).close_behavior(egui::PopupCloseBehavior::IgnoreClicks).width(field.rect.width()).show(|ui| {
        for s in found {
            ui.horizontal(|ui| {
                if ui.selectable_label(false, &s.text).clicked() {
                    chosen = Some((with_last_line(text, &s.text), s.clone()));
                }
                ui.weak(s.translations.iter().map(|(l, t)| format!("{l}: {t}")).collect::<Vec<_>>().join(", "));
            });
        }
    });
    chosen
}

/// The suggestions of a field for its typed text, kept between frames: worked out again when the text or the project
/// changed, and for a longer text only among the lines the shorter one matched while the dictionaries kept their size.
#[derive(Clone)]
struct Found {
    typed: String,
    generation: u64,
    sizes: (usize, usize),
    lines: std::sync::Arc<Vec<String>>,
    found: std::sync::Arc<Vec<translation::Suggestion>>,
}

/// The [`Found`] of `typed`, narrowed from `before` where it can.
fn found_now(prj: &crate::session::Prj, typed: &str, sizes: (usize, usize), before: Option<Found>) -> Found {
    let within = before.filter(|b| b.sizes == sizes && typed.to_lowercase().contains(&b.typed.to_lowercase()));
    let (found, lines) = translation::suggestions_within(prj, typed, 8, within.as_ref().map(|b| b.lines.as_slice()));
    Found { typed: typed.to_string(), generation: prj.generation(), sizes, lines: std::sync::Arc::new(lines), found: std::sync::Arc::new(found) }
}

#[cfg(test)]
mod tests;
