//! Plot frames and page templates (tabs of the forms window), the "save page as
//! template" dialog and the files of document pages.

use super::edit_copy;
use crate::session::Session;
use openecraft_core::document::Document;
use openecraft_core::engine::{FieldValue, Op, TypedOp};
use openecraft_core::frame::{self, PlotFrame};
use openecraft_core::model::PageKind;
use openecraft_core::ops;
use openecraft_core::page_templates::{self, PageTemplate};
use egui::{vec2, Color32, Sense};
use openecraft_i18n::tr;
use openecraft_ui::icons::{self, Icon};

#[derive(Default)]
pub struct PagesUi {
    /// Name of the frame shown in the plot frame tab.
    pub frame: String,
    /// New name of the edited frame.
    pub rename: String,
    /// Name entered in the "save page as template" dialog (open while set).
    pub template_name: Option<String>,
    /// The template being copied and the name of the copy as typed (a row below the templates).
    pub copy_template: Option<(String, String)>,
    /// Document page that gets the next loaded file; `None`: a new page.
    pub replace_document: Option<usize>,
}

pub enum TemplateAction {
    Import,
    Export,
}

/// A click of the plot frames or page templates tab, or a file for a document page, run by [`pages_step`] as one
/// undo step named by its command. None runs a command's step, as in the forms pane: the tabs work with the sheets
/// plugin switched off, and on the pages of old files, whose ids repeat, where a command's step is refused. Saving and
/// deleting a template use the core functions of the sheets commands (`page_templates::save` / `remove`); the
/// default frame and the frame delete do what those commands do; copy, rename, template insert and the documents
/// exist only in the pane.
#[derive(Clone, Debug)]
pub enum Step {
    /// An editable copy of the frame `from` named `name`.
    CopyFrame { from: String, name: String },
    /// The frame of that name becomes the frame of the pages that choose none.
    DefaultFrame(String),
    /// Deletes the project's frame of the row `index` named so (by its name when the frames changed since).
    DeleteFrame(usize, String),
    /// Renames the project's frame of the row `index` named `old`; the pages, page templates (also those of the
    /// standards), a pin and the project default that chose it follow.
    RenameFrame { index: usize, old: String, new: String },
    /// A new page from the template at the page index `at`.
    InsertTemplate(Box<PageTemplate>, usize),
    /// Saves the template, replacing the project's one of its name.
    SaveTemplate(Box<PageTemplate>),
    DeleteTemplate(String),
    /// A copy of the template `from` (a built-in one too) as the project's template `name`.
    CopyTemplate { from: String, name: String },
    /// Puts the built-in layout of the cover sheet (page index) on the page as items to edit.
    EditCover(usize),
    /// A file for the document page `replace` (when it still is one), otherwise a new document page after `after`.
    Document { replace: Option<usize>, after: usize, name: String, bytes: Vec<u8> },
}

/// Runs the click `step` as one undo step, an edit still open committed first. Gives the index of a page it added.
pub fn pages_step(session: &mut Session, step: Step) -> Result<Option<usize>, String> {
    let mut added = None;
    match step {
        Step::CopyFrame { from, name } => edit_copy(session, "copy_frame", |prj| {
            let f = PlotFrame { name, ..frame::find(prj, &from) };
            prj.forms.frames.push(f);
            Ok(())
        })?,
        Step::DefaultFrame(name) => edit_copy(session, "set_default_frame", |prj| {
            prj.forms.default_frame = name;
            Ok(())
        })?,
        Step::DeleteFrame(i, name) => edit_copy(session, "delete_frame", |prj| {
            prj.refuse_shadowed("plot_frame", &name)?;
            if let Some(i) = frame_row(prj, i, &name) {
                prj.forms.frames.remove(i);
                prj.drop_general_pin("plot_frame", &name);
            }
            Ok(())
        })?,
        Step::RenameFrame { index, old, new } => edit_copy(session, "rename_frame", |prj| {
            prj.refuse_shadowed("plot_frame", &old)?;
            prj.refuse_shadowed("plot_frame", &new)?;
            let Some(i) = frame_row(prj, index, &old) else { return Ok(()) };
            for pg in prj.pages.iter_mut().filter(|p| p.frame == old) {
                pg.frame.clone_from(&new);
            }
            // A standard that has a frame `old` of its own keeps its templates as they are.
            let standards = prj.standards.libraries.values_mut().filter(|l| !l.plot_frame.iter().any(|f| f.name == old)).flat_map(|l| l.page_template.iter_mut());
            for t in prj.page_templates.iter_mut().chain(standards).filter(|t| t.frame == old) {
                t.frame.clone_from(&new);
            }
            if prj.standards.pins.get("plot_frame").and_then(|p| p.get(&old)).is_some_and(|s| s == openecraft_core::model::standards::GENERAL) {
                let pins = prj.standards.pins.entry("plot_frame".into()).or_default();
                pins.remove(&old);
                pins.insert(new.clone(), openecraft_core::model::standards::GENERAL.into());
            }
            if prj.forms.default_frame == old {
                prj.forms.default_frame.clone_from(&new);
            }
            prj.forms.frames[i].name = new;
            Ok(())
        })?,
        Step::InsertTemplate(t, at) => edit_copy(session, "insert_page_template", |prj| {
            added = Some(page_templates::insert(prj, &t, at.min(prj.pages.len())));
            Ok(())
        })?,
        Step::SaveTemplate(t) => edit_copy(session, "save_page_template", |prj| page_templates::save(prj, *t))?,
        Step::DeleteTemplate(name) => edit_copy(session, "delete_page_template", |prj| page_templates::remove(prj, &name).map(|_| ()))?,
        Step::CopyTemplate { from, name } => edit_copy(session, "copy_page_template", |prj| {
            let t = openecraft_core::cover::copy_template(prj, &from, &name)?;
            page_templates::save(prj, t)
        })?,
        Step::EditCover(page) => edit_copy(session, "edit_cover_layout", |prj| openecraft_core::cover::edit_layout(prj, page).map(|_| ()))?,
        Step::Document { replace, after, name, bytes } => match replace.filter(|&i| session.prj.pages.get(i).is_some_and(|p| p.kind == PageKind::Document)) {
            Some(i) => edit_copy(session, "replace_document", |prj| {
                *prj.pages[i].graphics_mut().document_mut() = Some(Document::new(&name, &bytes));
                Ok(())
            })?,
            None => edit_copy(session, "add_document_page", |prj| {
                added = Some(ops::add_document_page(prj, after.min(prj.pages.len().saturating_sub(1)), &name, &bytes));
                Ok(())
            })?,
        },
    }
    Ok(added)
}

/// The row `i` of the project's frames when it still holds the frame `name`, otherwise the first frame of that name.
fn frame_row(prj: &openecraft_core::model::Project, i: usize, name: &str) -> Option<usize> {
    prj.forms.frames.get(i).is_some_and(|f| f.name == name).then_some(i).or_else(|| prj.forms.frames.iter().position(|f| f.name == name))
}

/// The project's frame of the row `i` as the controls leave it `after`, as an edit that stays open while the user
/// types or drags; the editor commits it when its main window sees no gesture.
pub fn open_frame(session: &mut Session, i: usize, after: PlotFrame) -> Result<(), String> {
    let forms = &session.prj.forms;
    if forms.frames.get(i).is_none_or(|f| f.same(&after)) {
        return Ok(());
    }
    session.prj.refuse_shadowed("plot_frame", &forms.frames[i].name)?;
    let mut next = forms.clone();
    next.frames[i] = after;
    // Made from the project's own field: the op fits.
    let op = TypedOp::set_field(FieldValue::forms(forms.clone()), FieldValue::forms(next));
    session.apply_ops(vec![Op::Typed(op)]).map_err(|e| e.to_string())
}

/// The selected frame, including authored artwork and live page fields.
pub fn frame_preview(ui: &mut egui::Ui, f: &PlotFrame, prj: &openecraft_core::model::Project, page_i: usize) {
    let (w, h) = f.size();
    let k = (220.0 / w).min(160.0 / h);
    let (resp, painter) = ui.allocate_painter(vec2(w * k + 4.0, h * k + 4.0), Sense::hover());
    let o = resp.rect.min + vec2(2.0, 2.0);
    painter.rect_filled(egui::Rect::from_min_size(o, vec2(w*k,h*k)), 0.0, Color32::WHITE);
    let pal = crate::editor::Palette::new(false);
    let mut draw = crate::editor::EguiDraw { painter: &painter, origin: o, zoom: k, pal: &pal, force: None, mirror: None, textures: None, links: Vec::new() };
    openecraft_core::render::draw_plot_frame(&mut draw, prj, page_i, f);
    let stroke = egui::Stroke::new(1.0, pal.highlight);
    for r in area_rects(f) {
        painter.rect_stroke(egui::Rect::from_min_max(o + r.min.to_vec2() * k, o + r.max.to_vec2() * k), 0.0, stroke, egui::StrokeKind::Inside);
    }
}

/// A click in the path areas of the frame tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Areas {
    /// The even columns and rows become path areas to change one by one.
    Free,
    /// Back to the even columns and rows.
    Even,
    /// A column (`true`) or row after the last one, of its size.
    Add(bool),
    /// Removes column (`true`) or row `i`; the last one removed: the even ones again.
    Remove(bool, usize),
}

/// Runs the click `e` on the path areas of `f`; the dialog then writes `f` through [`open_frame`].
pub fn edit_areas(f: &mut PlotFrame, e: Areas) {
    match e {
        Areas::Free => {
            if f.column_areas.is_empty() {
                f.column_areas = (0..f.column_count()).map(|i| f.column_span(i).into()).collect();
            }
            if f.row_areas.is_empty() {
                f.row_areas = (0..f.row_count()).map(|i| f.row_span(i).into()).collect();
            }
        }
        Areas::Even => {
            f.column_areas.clear();
            f.row_areas.clear();
        }
        Areas::Add(columns) => {
            let areas = if columns { &mut f.column_areas } else { &mut f.row_areas };
            if let Some(&[at, size]) = areas.last() {
                areas.push([at + size, size]);
            }
        }
        Areas::Remove(columns, i) => {
            let areas = if columns { &mut f.column_areas } else { &mut f.row_areas };
            if i < areas.len() {
                areas.remove(i);
            }
        }
    }
}

/// The path areas of `f` in paper mm, columns first, each over the height or width of the drawing area; none for
/// the even grid.
pub fn area_rects(f: &PlotFrame) -> Vec<egui::Rect> {
    let a = f.area();
    let columns = f.column_areas.iter().map(|&[x, w]| egui::Rect::from_min_size(egui::pos2(x, a.min.y), vec2(w, a.height())));
    let rows = f.row_areas.iter().map(|&[y, h]| egui::Rect::from_min_size(egui::pos2(a.min.x, y), vec2(a.width(), h)));
    columns.chain(rows).collect()
}

/// The table of the path areas of `f`: start and size per column and row, or the button that makes the even ones
/// free. Gives the click on a button.
pub fn areas_ui(ui: &mut egui::Ui, f: &mut PlotFrame) -> Option<Areas> {
    let mut click = None;
    if f.column_areas.is_empty() && f.row_areas.is_empty() {
        ui.horizontal(|ui| {
            ui.label(tr("Even columns and rows"));
            if ui.button(tr("Set one by one")).on_hover_text(tr("Path areas with their own position and size, e.g. for a freely drawn frame")).clicked() {
                click = Some(Areas::Free);
            }
        });
        return click;
    }
    for (columns, title, id) in [(true, tr("Columns: left edge / width (mm)"), "frame_column_areas"), (false, tr("Rows: top edge / height (mm)"), "frame_row_areas")] {
        ui.label(title);
        let areas = if columns { &mut f.column_areas } else { &mut f.row_areas };
        if areas.is_empty() && ui.button(tr("Set one by one")).clicked() {
            click = Some(Areas::Free);
        }
        egui::Grid::new(id).num_columns(4).spacing([6.0, 2.0]).show(ui, |ui| {
            for (i, [at, size]) in areas.iter_mut().enumerate() {
                ui.label(format!("{}", i + 1));
                ui.add(egui::DragValue::new(at).range(0.0..=5000.0).clamp_existing_to_range(false).speed(0.5));
                ui.add(egui::DragValue::new(size).range(0.1..=5000.0).clamp_existing_to_range(false).speed(0.5));
                if icons::button(ui, Icon::Delete, tr("Delete")).clicked() {
                    click = Some(Areas::Remove(columns, i));
                }
                ui.end_row();
            }
        });
        if !areas.is_empty() && ui.add(egui::Button::new(if columns { tr("Add column") } else { tr("Add row") })).clicked() {
            click = Some(Areas::Add(columns));
        }
    }
    if ui.button(tr("Even")).on_hover_text(tr("Back to the even columns and rows")).clicked() {
        click = Some(Areas::Even);
    }
    click
}
