//! Forms window: title block editor (lines, rectangles, texts with placeholders)
//! and report forms (columns, order, rows per page, own drawn forms).

use openecraft_core::forms::FormItemExt;
use openecraft_ui::icons::{self, Icon};
use openecraft_i18n::{tr, tr_fmt};
use crate::editor::{EguiDraw, Palette, Textures};
use openecraft_core::forms::{self, Form, FormItem, Forms, Picture, ReportForm, Stamp};
use openecraft_core::geom::{p, P};
use openecraft_core::model::{Project, ReportId};
use openecraft_core::render::Ink;
use openecraft_core::params::Text;
use openecraft_core::symbols::Anchor;
use crate::handles::{Handle, Handles, Turn};
use openecraft_canvas::text_host::{Screen, TextHost};
use openecraft_core::text_fields::{self, Format, TextField};
use egui::{vec2, PointerButton, Pos2, RichText, Sense, Stroke};
use openecraft_core::grips::form as form_grips;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    TitleBlocks,
    Reports,
    Frames,
    PageTemplates,
}

#[derive(Default)]
pub struct FormsUi {
    pub open: bool,
    pub tab: Tab,
    /// Name of the edited title block.
    pub form: String,
    pub item: Option<usize>,
    pub drag: Option<P>,
    /// The grip of the selected element being dragged and the point it was last
    /// dragged to.
    pub grip: Option<(form_grips::Grab, Option<P>)>,
    /// The selected element being turned.
    pub turning: Option<(form_grips::Turning, Turn)>,
    pub report: Option<ReportId>,
    /// Edited report scheme; empty: the report's form.
    pub scheme: String,
    /// Part of a drawn report form being edited: the row drawing (or the page graphics).
    pub layout_row: bool,
    /// Textures of the pictures in the previews.
    pub textures: Textures,
    /// The selected image element asks for a file.
    pub choose_picture: bool,
    /// File chosen for the selected image element.
    pub picture: Option<Picture>,
    /// The text typed into a name field, as typed.
    pub typed_name: Option<TypedName>,
    /// The field of `typed_name` had the focus in this frame.
    pub typed_seen: bool,
    /// Text mode of the title block being edited (`openecraft_canvas::text_host`); None: off.
    pub texts: Option<openecraft_canvas::text_host::TextMode>,
}

/// The text typed into the name field `field` of the project `project` (its window) over the stored name `old`: the
/// project keeps the name while the field has the focus, the rename runs once it is left (`App::forms_typed_left`).
#[derive(Clone, Debug, PartialEq)]
pub struct TypedName {
    pub project: u32,
    pub field: egui::Id,
    pub old: Named,
    pub typed: String,
}

impl TypedName {
    /// The text to show in the field `field` of the project `project` over the stored name `old`: the typed one while
    /// it is still for them.
    pub fn text(&self, project: u32, field: egui::Id, old: &Named) -> Option<&str> {
        (self.project == project && self.field == field && self.old == *old).then_some(self.typed.as_str())
    }
}

/// A title block of the project or a scheme of a report, by its name as stored.
#[derive(Clone, Debug, PartialEq)]
pub enum Named {
    TitleBlock(String),
    Scheme(ReportId, String),
}

impl Named {
    pub fn name(&self) -> &str {
        match self {
            Named::TitleBlock(n) | Named::Scheme(_, n) => n,
        }
    }
}

/// How the controls of a frame changed what they show: a value control keeps the edit open while the user types or
/// drags (one undo step at the commit after the gesture), a button makes a step of its own, named by its command.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Edit {
    #[default]
    None,
    Open,
    Step(&'static str),
}

impl Edit {
    /// A value control `changed`.
    pub fn changed(&mut self, changed: bool) {
        if changed && *self == Edit::None {
            *self = Edit::Open;
        }
    }

    /// A button of `command` was `clicked`.
    pub fn clicked(&mut self, clicked: bool, command: &'static str) {
        if clicked {
            *self = Edit::Step(command);
        }
    }

    /// The edits of the controls `other` too.
    pub fn and(&mut self, other: Edit) {
        match other {
            Edit::None => {}
            Edit::Open => self.changed(true),
            Edit::Step(command) => self.clicked(true, command),
        }
    }
}

/// A part of the forms as an edit of the pane leaves it.
#[derive(Clone, Debug, PartialEq)]
pub enum Put {
    /// The project's title block of that name (the first of it).
    TitleBlock(String, Form),
    /// The form of a report, or of its scheme of that name.
    Report(ReportId, String, ReportForm),
    Stamp(Stamp),
}

/// Writes `put` into `forms`; fails when the form it names is gone.
pub fn put(forms: &mut Forms, put: Put) -> Result<(), String> {
    match put {
        Put::TitleBlock(name, form) => *forms.title_blocks.iter_mut().find(|f| f.name == name).ok_or_else(|| tr_fmt!("No title block of the project named {}", name))? = form,
        Put::Report(kind, scheme, form) if scheme.is_empty() => {
            if form == ReportForm::default() {
                forms.reports.remove(&kind);
            } else {
                forms.reports.insert(kind, form);
            }
        }
        Put::Report(kind, scheme, form) => forms.schemes.iter_mut().find(|s| s.kind == kind && s.name == scheme).ok_or_else(|| tr_fmt!("Unknown scheme: {}", scheme))?.form = form,
        Put::Stamp(stamp) => forms.stamp = stamp,
    }
    Ok(())
}

/// What a button of the pane does to the forms of the project beside editing one: one undo step each.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// A copy of the title block of that name, built-in ones too, with a name of its own.
    CopyTitleBlock(String),
    NewTitleBlock,
    /// The title block of that name for the pages that choose none.
    DefaultTitleBlock(String),
    /// The title block of that name for the pages of a type that choose none; empty: the project default.
    PageTypeTitleBlock(String, String),
    /// The suggested texts of the stamp in the current language.
    SuggestStamp,
    DeleteTitleBlock(String),
    /// A scheme of the report with the form of its scheme of that name (empty: the report's form).
    NewScheme(ReportId, String),
    DeleteScheme(ReportId, String),
    /// A button inside a form (its command, the form as it leaves it).
    Put(&'static str, Box<Put>),
}

/// `name`, or with `+` added until no title block has it.
pub fn unused(prj: &Project, mut name: String) -> String {
    let names = forms::names(prj);
    while names.contains(&name) {
        name.push('+');
    }
    name
}

impl FormsUi {
    pub fn select(&mut self, item: Option<usize>) {
        self.item = item;
    }

    pub fn selected(&self) -> Option<usize> {
        self.item
    }

    /// Drops the name typed in the project `project`: its window closed, or another project replaced it.
    pub fn forget_typed(&mut self, project: u32) {
        self.typed_name.take_if(|t| t.project == project);
    }

    pub fn busy(&self) -> bool {
        self.drag.is_some() || self.grip.is_some() || self.turning.is_some() || self.texts.as_ref().is_some_and(|t| t.dragging())
    }

    /// A file was chosen for the selected image element.
    pub fn picture_loaded(&mut self, pic: Picture) {
        self.picture = Some(pic);
    }

    /// Opens the report form of a report.
    pub fn open_report(&mut self, kind: ReportId) {
        self.open = true;
        self.tab = Tab::Reports;
        self.report = Some(kind);
    }
}

pub enum Action {
    Import,
    Export,
    /// Load the company's form library of the parts server.
    LoadCompany,
    /// Store the project's own forms as the company's form library.
    PublishCompany,
}


/// A single-line field over the stored name `old` of the project `project`, showing the text typed for it (`typed`).
/// Gives the text when it changed, and whether the field of the text has the focus.
pub fn name_field(ui: &mut egui::Ui, salt: &str, project: u32, typed: Option<&TypedName>, old: Named) -> (Option<TypedName>, bool) {
    let field = egui::Id::NULL.with(("forms_name", salt));
    let shown = typed.and_then(|t| t.text(project, field, &old));
    let mut text = shown.unwrap_or(old.name()).to_string();
    let r = ui.add(egui::TextEdit::singleline(&mut text).id(field).desired_width(320.0));
    let focused = r.has_focus() && (shown.is_some() || r.changed());
    (r.changed().then_some(TypedName { project, field, old, typed: text }), focused)
}

/// The rows per page of a report form: the default of the form being edited, as a
/// table or as its graphic; fixed for a graphic with a fixed number of rows. Gives whether it changed.
pub fn rows_field(ui: &mut egui::Ui, form: &mut ReportForm, kind: ReportId) -> bool {
    ui.label(tr("Rows per page"));
    let graphic = form.graphic && form.layout.is_none() && openecraft_core::report_blocks::has_graphic(kind);
    let default_rows = openecraft_core::report_blocks::page_rows(kind, None, graphic);
    let fixed = openecraft_core::report_blocks::fixed_rows(kind, graphic);
    let mut rows = fixed.unwrap_or(if form.rows == 0 { default_rows } else { form.rows });
    let changed = ui.add_enabled(fixed.is_none(), egui::DragValue::new(&mut rows).range(5..=80).clamp_existing_to_range(false)).changed();
    if changed {
        form.rows = if rows == default_rows { 0 } else { rows };
    }
    ui.end_row();
    changed
}

/// The drag value `dv` makes over `v`; its response tells a change only when `v` moved: egui tells one in every
/// frame for a number that is none (NaN, as a file may hold it), which stays as it is until dragged or typed.
pub fn drag(ui: &mut egui::Ui, v: &mut f32, dv: impl FnOnce(egui::DragValue<'_>) -> egui::DragValue<'_>) -> egui::Response {
    let before = v.to_bits();
    let mut r = ui.add(dv(egui::DragValue::new(v)));
    if v.to_bits() == before {
        r.flags.remove(egui::response::Flags::CHANGED);
    }
    r
}

/// Title of a column stored in a form (its key, or the name of an older file).
pub fn title_of<'a>(column: &'a str, headers: &[&str], titles: &[&'a str]) -> &'a str {
    headers.iter().position(|h| *h == column).map(|i| titles[i]).unwrap_or(column)
}

/// Shown columns in their order, then the hidden ones; with their widths. `headers`
/// are the keys stored in the form, `titles` what the user sees, `on_demand` the columns shown
/// only when the form names them (the part data of the bill of materials); returns the edit and
/// a shown column to move (its header) with the one to put it before, for `move_report_column`.
pub fn columns_editor(ui: &mut egui::Ui, form: &mut ReportForm, headers: &[&str], titles: &[&str], widths: &[f32], on_demand: &[usize]) -> (Edit, Option<(String, Option<String>)>) {
    ui.label(RichText::new(tr("Columns")).strong());
    let table = openecraft_core::table::Table { headers: headers.iter().map(|h| Text::Owned(h.to_string())).collect(), on_demand: on_demand.to_vec(), ..Default::default() };
    let shown: Vec<usize> = forms::report_columns(Some(form), &table);
    let mut order: Vec<(usize, bool)> = shown.iter().map(|&c| (c, true)).collect();
    order.extend((0..headers.len()).filter(|c| !shown.contains(c)).map(|c| (c, false)));
    let (mut edit, mut changed) = (Edit::None, false);
    // Only the shown columns keep an order: the hidden ones do not move.
    let n = shown.len();
    let mut step = None;
    for (pos, (c, on)) in order.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            if ui.add_enabled_ui(pos > 0 && pos < n, |ui| icons::button(ui, Icon::Upload, tr("Move up"))).inner.clicked() {
                step = Some((pos, true));
            }
            if ui.add_enabled_ui(pos + 1 < n, |ui| icons::button(ui, Icon::Download, tr("Move down"))).inner.clicked() {
                step = Some((pos, false));
            }
            let h = headers[*c];
            let mut w = form.widths.get(h).copied().unwrap_or(widths[*c]);
            if drag(ui, &mut w, |d| d.speed(0.05).range(0.1..=10.0).clamp_existing_to_range(false)).on_hover_text(tr("Relative column width")).changed() {
                edit.changed(true);
                if (w - widths[*c]).abs() < 0.001 {
                    form.widths.remove(h);
                } else {
                    form.widths.insert(h.to_string(), w);
                }
            }
            let title = |a: Anchor| match a {
                Anchor::Left => tr("Left"),
                Anchor::Center => tr("Centre"),
                Anchor::Right => tr("Right"),
            };
            let mut align = form.align.get(h).copied().unwrap_or(Anchor::Left);
            let mut aligned = false;
            egui::ComboBox::from_id_salt(("rfalign", *c)).selected_text(title(align)).width(72.0).show_ui(ui, |ui| {
                for a in [Anchor::Left, Anchor::Center, Anchor::Right] {
                    aligned |= ui.selectable_value(&mut align, a, title(a)).changed();
                }
            });
            if aligned {
                edit.changed(true);
                if align == Anchor::Left {
                    form.align.remove(h);
                } else {
                    form.align.insert(h.to_string(), align);
                }
            }
            let mut total = form.totals.iter().any(|t| t == h);
            if ui.checkbox(&mut total, tr("Total")).on_hover_text(tr("Sums the column in a row below the last row of the report")).changed() {
                edit.changed(true);
                form.totals.retain(|t| t != h);
                if total {
                    form.totals.push(h.to_string());
                }
            }
            changed |= ui.checkbox(on, titles[*c]).changed();
        });
    }
    edit.changed(changed);
    if let Some((column, before)) = step.and_then(|(pos, up)| openecraft_core::model::list_step(&shown, pos, up)) {
        return (edit, Some((headers[column].to_string(), before.map(|c| headers[c].to_string()))));
    }
    if changed {
        let cols: Vec<usize> = order.iter().filter(|(_, on)| *on).map(|(c, _)| *c).collect();
        form.columns = if cols.is_empty() { Vec::new() } else { forms::column_list(&table, &cols) };
    }
    (edit, None)
}

/// Gives whether the column changed.
pub fn column_combo(ui: &mut egui::Ui, id: (&str, usize), column: &mut String, headers: &[&str], titles: &[&str]) -> bool {
    let selected = title_of(column, headers, titles).to_string();
    let mut changed = false;
    egui::ComboBox::from_id_salt(id).selected_text(selected).width(160.0).show_ui(ui, |ui| {
        for (h, title) in headers.iter().zip(titles) {
            changed |= ui.selectable_value(column, h.to_string(), *title).changed();
        }
    });
    changed
}

pub fn filter_editor(ui: &mut egui::Ui, form: &mut ReportForm, headers: &[&str], titles: &[&str]) -> Edit {
    ui.label(RichText::new(tr("Filter")).strong()).on_hover_text(tr("Only rows that pass all filters are shown"));
    let mut edit = Edit::None;
    let mut remove = None;
    for (i, f) in form.filters.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            let mut changed = column_combo(ui, ("rffcol", i), &mut f.column, headers, titles);
            egui::ComboBox::from_id_salt(("rffop", i)).selected_text(f.op.title()).width(120.0).show_ui(ui, |ui| {
                for op in forms::FilterOp::ALL {
                    changed |= ui.selectable_value(&mut f.op, op, op.title()).changed();
                }
            });
            if f.op.has_value() {
                changed |= ui.add(egui::TextEdit::singleline(&mut f.value).desired_width(120.0)).changed();
            }
            edit.changed(changed);
            if icons::button(ui, Icon::Delete, tr("Remove")).clicked() {
                remove = Some(i);
            }
        });
    }
    if let Some(i) = remove {
        form.filters.remove(i);
        edit.clicked(true, "remove_report_filter");
    }
    if icons::text_button(ui, Icon::Plus, tr("Add filter")).clicked() {
        form.filters.push(forms::RowFilter { column: headers.first().map(|h| h.to_string()).unwrap_or_default(), ..Default::default() });
        edit.clicked(true, "add_report_filter");
    }
    edit
}

pub fn sort_editor(ui: &mut egui::Ui, form: &mut ReportForm, headers: &[&str], titles: &[&str]) -> Edit {
    ui.label(RichText::new(tr("Sort order")).strong());
    let mut edit = Edit::None;
    let mut remove = None;
    for (i, k) in form.sort.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            edit.changed(column_combo(ui, ("rfscol", i), &mut k.column, headers, titles));
            edit.changed(ui.checkbox(&mut k.descending, tr("Descending")).changed());
            if icons::button(ui, Icon::Delete, tr("Remove")).clicked() {
                remove = Some(i);
            }
        });
    }
    if let Some(i) = remove {
        form.sort.remove(i);
        edit.clicked(true, "remove_sort_key");
    }
    if icons::text_button(ui, Icon::Plus, tr("Add sort key")).clicked() {
        form.sort.push(forms::SortKey { column: headers.first().map(|h| h.to_string()).unwrap_or_default(), descending: false });
        edit.clicked(true, "add_sort_key");
    }
    edit
}

/// The text elements of a title block in text mode, drawn with the values of a page (`value`).
/// They have no automatic place to go back to: Discard takes them back to how they were when
/// text mode began.
struct FormTexts<'a> {
    items: &'a mut Vec<FormItem>,
    value: &'a dyn Fn(&str) -> String,
}

impl TextHost for FormTexts<'_> {
    fn fields(&self) -> Vec<TextField> {
        text_fields::form::fields(self.items, self.value)
    }
    fn origin(&self, id: u64) -> P {
        self.items.get(id as usize).map_or(P::default(), text_fields::form::origin)
    }
    fn place(&mut self, id: u64, from: P, delta: P) {
        if let Some(it) = self.items.get_mut(id as usize) {
            text_fields::form::place(it, from + delta);
        }
    }
    fn format_of(&self, id: u64) -> Format {
        self.items.get(id as usize).map_or(Format::default(), text_fields::form::format_of)
    }
    fn set_format(&mut self, id: u64, f: &Format) {
        if let Some(it) = self.items.get_mut(id as usize) {
            text_fields::form::set_format(it, f);
        }
    }
    fn reset(&mut self, _: u64) {}
    fn resets(&self) -> bool {
        false
    }
    fn grid(&self) -> f32 {
        0.5
    }
    fn keep(&self, id: u64) -> Option<String> {
        self.items.get(id as usize).and_then(|it| serde_json::to_string(it).ok())
    }
    fn restore(&mut self, id: u64, kept: &str) {
        if let (Ok(back), Some(it)) = (serde_json::from_str::<FormItem>(kept), self.items.get_mut(id as usize)) {
            *it = back;
        }
    }
}

/// The button of text mode above the editable title block (also Shift+T over it).
fn text_mode_button(ui: &mut egui::Ui, fu: &mut FormsUi) {
    let on = fu.texts.is_some();
    if ui.selectable_label(on, tr("Text mode")).on_hover_text(tr("Shows the texts of the title block to place, turn and format them (Shift+T); Esc ends")).clicked() {
        fu.texts = if on { None } else { Some(Default::default()) };
    }
}

/// Title block drawn with the values of the current page; with `edit` its items
/// can be picked and dragged, or in text mode its texts placed and formatted. Gives whether
/// one was changed.
pub fn preview(ui: &mut egui::Ui, fu: &mut FormsUi, prj: &Project, page: usize, form: &mut Form, edit: bool) -> bool {
    if edit {
        text_mode_button(ui, fu);
    } else {
        fu.texts = None;
    }
    let width = ui.available_width().clamp(400.0, 1400.0);
    let zoom = width / forms::AREA_W;
    let (resp, painter) = ui.allocate_painter(vec2(width, forms::AREA_H * zoom + 8.0), Sense::click_and_drag());
    let pal = Palette::new(ui.visuals().dark_mode);
    painter.rect_filled(resp.rect, 2.0, pal.paper);
    let origin = resp.rect.min + vec2(0.0, 4.0);
    let (to_screen, to_world) = (move |q: P| origin + vec2(q.x, q.y) * zoom, move |s: Pos2| p((s.x - origin.x) / zoom, (s.y - origin.y) / zoom));
    let screen = Screen { to_screen: &to_screen, to_world: &to_world };
    let value = |t: &str| forms::fill(t, prj, page);
    if edit && resp.hovered() && ui.input(|i| i.modifiers.shift_only() && i.key_pressed(egui::Key::T)) && !ui.ctx().egui_wants_keyboard_input() {
        fu.texts = if fu.texts.is_some() { None } else { Some(Default::default()) };
    }
    let before = form.items.clone();
    if let (true, Some(t)) = (edit, fu.texts.as_mut()) {
        let mut host = FormTexts { items: &mut form.items, value: &value };
        t.update(&host);
        let out = t.input(ui, &resp, resp.rect, &screen, &mut host, resp.hovered() || resp.has_focus());
        if let Some(click) = out.leave {
            fu.texts = None;
            fu.item = click.and_then(|q| form.items.iter().enumerate().map(|(i, it)| (i, it.distance(q))).filter(|(_, d)| *d <= 6.0 / zoom).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i));
        }
    } else if edit {
        pick(fu, &resp, ui, &mut form.items, origin, zoom);
    }
    load_pictures(ui.ctx(), fu, prj, &form.items);
    let mut d = EguiDraw { painter: &painter, origin, zoom, pal: &pal, force: None, mirror: None, textures: Some(&fu.textures), links: Vec::new() };
    forms::draw_at(&mut d, form, prj, page, p(0.0, 0.0), 1.0);
    image_outlines(&painter, &pal, &form.items, prj, origin, zoom);
    if let Some(item) = fu.item.filter(|_| fu.texts.is_none()).and_then(|i| form.items.get(i)) {
        // Also when its condition hides it on this page.
        let ctx = forms::Context { logo: prj.info.logo.as_ref(), page_type: None, value: &|t| forms::fill(t, prj, page) };
        mark_selected(&painter, &pal, item, origin, zoom, &|s| forms::draw_items(s, std::slice::from_ref(item), p(0.0, 0.0), 1.0, &ctx));
    }
    if let (true, Some(t)) = (edit, fu.texts.as_mut()) {
        let mut host = FormTexts { items: &mut form.items, value: &value };
        t.draw(ui, &painter, &pal, resp.rect, &screen, &mut host);
    } else if edit {
        draw_handles(ui, fu, &form.items, (&painter, &pal), (origin, zoom), resp.hover_pos());
    }
    // The format bar of text mode changes the texts while drawing.
    form.items != before
}

/// The stamp drawn across all pages by the state of the revision workflow: `s`, the stamp of `prj` being edited.
/// Gives what changed and whether the suggested texts were asked for.
pub fn stamp_editor(ui: &mut egui::Ui, prj: &Project, s: &mut Stamp) -> (Edit, bool) {
    ui.weak(tr("A large text across every page, e.g. DRAFT while a revision is being prepared; texts take placeholders, empty: no stamp."));
    let mut edit = Edit::None;
    egui::Grid::new("stampgrid").num_columns(2).show(ui, |ui| {
        for (label, text) in [(tr("Draft"), &mut s.draft), (tr("In review"), &mut s.review), (tr("Approved"), &mut s.approved), (tr("Released"), &mut s.released)] {
            ui.label(label);
            edit.changed(ui.add(egui::TextEdit::singleline(text).desired_width(240.0)).changed());
            ui.end_row();
        }
        ui.label(tr("Size"));
        edit.changed(drag(ui, &mut s.size, |d| d.speed(0.5).range(0.0..=200.0).clamp_existing_to_range(false).suffix(" mm")).on_hover_text(tr("0 = fitted to the page")).changed());
        ui.end_row();
        ui.label(tr("Angle"));
        edit.changed(drag(ui, &mut s.angle, |d| d.speed(1.0).range(-90.0..=90.0).clamp_existing_to_range(false).suffix(" °")).changed());
        ui.end_row();
        ui.label(tr("Colour"));
        edit.changed(ui.color_edit_button_srgb(&mut s.color).changed());
        ui.end_row();
    });
    let now = forms::stamp_text(prj).map(str::to_string).unwrap_or_else(|| tr("(none)").to_string());
    let suggest = ui.horizontal(|ui| {
        let suggest = ui.button(tr("Suggested texts")).on_hover_text(tr("DRAFT, FOR APPROVAL and APPROVED in the current language; nothing once released")).clicked();
        ui.weak(tr_fmt!("Shown now: {}", now));
        suggest
    });
    (edit, suggest.inner)
}

/// Loads the textures of the pictures of `items` and of the project logo.
pub fn load_pictures(ctx: &egui::Context, fu: &mut FormsUi, prj: &openecraft_core::model::Project, items: &[FormItem]) {
    let mut pics: Vec<Picture> = prj.info.logo.iter().cloned().collect();
    pics.extend(items.iter().filter_map(|it| match it {
        FormItem::Image { picture: Some(pic), .. } => Some(pic.clone()),
        _ => None,
    }));
    crate::editor::load_pictures(ctx, &mut fu.textures, &pics);
}

/// Outlines of the image elements that show nothing (project logo not set), so
/// that they can be found and picked.
pub fn image_outlines(painter: &egui::Painter, pal: &Palette, items: &[FormItem], prj: &openecraft_core::model::Project, origin: egui::Pos2, zoom: f32) {
    for it in items {
        if let FormItem::Image { a, b, picture: None, .. } = it {
            if prj.info.logo.is_none() {
                let r = egui::Rect::from_two_pos(origin + vec2(a.x, a.y) * zoom, origin + vec2(b.x, b.y) * zoom);
                painter.rect_stroke(r, 0.0, Stroke::new(1.0, pal.frame), egui::StrokeKind::Inside);
                painter.text(r.center(), egui::Align2::CENTER_CENTER, tr("Project logo"), egui::FontId::proportional(11.0), pal.frame);
            }
        }
    }
}

/// Highlights the selected element: texts and lines drawn in the selection colour
/// (`draw`), images and QR codes by a frame.
pub fn mark_selected(painter: &egui::Painter, pal: &Palette, item: &FormItem, origin: egui::Pos2, zoom: f32, draw: &dyn Fn(&mut EguiDraw)) {
    let at = |q: P| origin + vec2(q.x, q.y) * zoom;
    match item {
        FormItem::Image { .. } | FormItem::Qr { .. } => {
            let (a, b) = forms::items_bounds(std::slice::from_ref(item)).unwrap_or_default();
            painter.rect_stroke(egui::Rect::from_two_pos(at(a), at(b)), 0.0, Stroke::new(1.5, pal.selected), egui::StrokeKind::Outside);
        }
        _ => {
            let mut s = EguiDraw { painter, origin, zoom, pal, force: Some(Ink::Selected), mirror: None, textures: None, links: Vec::new() };
            draw(&mut s);
        }
    }
    if let FormItem::Text { pos, .. } = item {
        painter.circle_stroke(at(*pos), 3.0, Stroke::new(1.0, pal.selected));
    }
}

/// Buttons that add a line, rectangle, text (`text`) or label around `mid`; returns
/// the index of the new element.
pub fn add_buttons(ui: &mut egui::Ui, items: &mut Vec<FormItem>, mid: P, text: &str) -> Option<usize> {
    let mut added = None;
    ui.horizontal_wrapped(|ui| {
        let new = [
            (tr("➕ Line"), FormItem::line(mid - p(20.0, 0.0), mid + p(20.0, 0.0), 0.25)),
            (tr("➕ Rectangle"), FormItem::rect(mid - p(20.0, 8.0), mid + p(20.0, 8.0), 0.25, false)),
            (tr("➕ Text"), FormItem::text(mid, text, 2.5, Anchor::Left)),
            (tr("➕ Label"), FormItem::label(mid, "Label", 1.6, 0.0)),
            (tr("➕ Image"), FormItem::image(mid - p(15.0, 8.0), mid + p(15.0, 8.0), None)),
            (tr("➕ QR code"), FormItem::qr(mid - p(10.0, 10.0), 20.0, "{project} {page}")),
        ];
        for (label, item) in new {
            if ui.button(label).clicked() {
                items.push(item);
                added = Some(items.len() - 1);
            }
        }
    });
    added
}

/// The elements as a list; returns the one clicked.
pub fn item_list(ui: &mut egui::Ui, id: &str, items: &[FormItem], selected: Option<usize>) -> Option<usize> {
    let mut clicked = None;
    egui::ScrollArea::vertical().id_salt(id).max_height(220.0).show(ui, |ui| {
        for (i, it) in items.iter().enumerate() {
            let summary = match it {
                FormItem::Text { text, .. } | FormItem::Qr { text, .. } => format!("{}: {text}", it.kind_name()),
                FormItem::Line { a, b, .. } | FormItem::Rect { a, b, .. } | FormItem::Image { a, b, .. } => format!("{}: {:.1},{:.1} – {:.1},{:.1}", it.kind_name(), a.x, a.y, b.x, b.y),
            };
            if ui.selectable_label(selected == Some(i), summary).clicked() {
                clicked = Some(i);
            }
        }
    });
    clicked
}

/// Properties of the selected element; gives what changed.
pub fn item_properties(ui: &mut egui::Ui, fu: &mut FormsUi, items: &mut Vec<FormItem>) -> Edit {
    let Some(i) = fu.item.filter(|i| *i < items.len()) else {
        ui.weak(tr("Select an element in the list or the drawing."));
        return Edit::None;
    };
    let mut edit = Edit::None;
    if let (Some(pic), FormItem::Image { picture, .. }) = (fu.picture.take(), &mut items[i]) {
        *picture = Some(pic);
        edit.clicked(true, "form_picture");
    }
    let mut delete = false;
    let mut duplicate = false;
    let mut changed = false;
    let pt = |ui: &mut egui::Ui, label: &str, q: &mut P| {
        ui.label(label);
        let r = ui.horizontal(|ui| {
            // Not limited to the area: a form may reach beyond it (e.g. a cover page).
            drag(ui, &mut q.x, |d| d.speed(0.5).prefix("x ")).changed() | drag(ui, &mut q.y, |d| d.speed(0.5).prefix("y ")).changed()
        });
        ui.end_row();
        r.inner
    };
    ui.label(RichText::new(items[i].kind_name()).strong());
    egui::Grid::new("tbitem").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        changed |= size_rows(ui, &mut items[i]);
        match &mut items[i] {
        FormItem::Line { a, b, width, color, dashed, .. } => {
            changed |= pt(ui, tr("Start"), a) | pt(ui, tr("End"), b);
            ui.label(tr("Line width"));
            changed |= drag(ui, width, |d| d.speed(0.05).range(0.05..=2.0).clamp_existing_to_range(false).suffix(" mm")).changed();
            ui.end_row();
            changed |= color_row(ui, color);
            ui.label(tr("Dashed"));
            changed |= ui.checkbox(dashed, "").changed();
            ui.end_row();
        }
        FormItem::Rect { a, b, width, fill, color, dashed, .. } => {
            changed |= pt(ui, tr("Corner"), a) | pt(ui, tr("Corner"), b);
            ui.label(tr("Line width"));
            changed |= drag(ui, width, |d| d.speed(0.05).range(0.0..=2.0).clamp_existing_to_range(false).suffix(" mm")).changed();
            ui.end_row();
            ui.label(tr("Filled"));
            changed |= ui.checkbox(fill, "").changed();
            ui.end_row();
            changed |= color_row(ui, color);
            ui.label(tr("Dashed"));
            changed |= ui.checkbox(dashed, "").changed();
            ui.end_row();
        }
        FormItem::Qr { a, size, text, .. } => {
            ui.label(tr("Text"));
            changed |= ui.add(egui::TextEdit::multiline(text).desired_rows(2).desired_width(220.0)).on_hover_text(tr("Placeholders are filled, e.g. a link with {project} and {page}")).changed();
            ui.end_row();
            changed |= pt(ui, tr("Corner"), a);
            ui.label(tr("Size"));
            changed |= drag(ui, size, |d| d.speed(0.5).range(5.0..=200.0).clamp_existing_to_range(false).suffix(" mm")).changed();
            ui.end_row();
        }
        FormItem::Text { pos, text, size, anchor, label, max_width, width_factor, bold, italic, angle, color, .. } => {
            ui.label(tr("Text"));
            changed |= ui.add(egui::TextEdit::multiline(text).desired_rows(2).desired_width(220.0)).changed();
            ui.end_row();
            changed |= pt(ui, tr("Position"), pos);
            ui.label(tr("Size"));
            changed |= drag(ui, size, |d| d.speed(0.1).range(0.8..=20.0).clamp_existing_to_range(false).suffix(" mm")).changed();
            ui.end_row();
            ui.label(tr("Alignment"));
            ui.horizontal(|ui| {
                changed |= ui.selectable_value(anchor, Anchor::Left, tr("Left")).changed();
                changed |= ui.selectable_value(anchor, Anchor::Center, tr("Centre")).changed();
                changed |= ui.selectable_value(anchor, Anchor::Right, tr("Right")).changed();
            });
            ui.end_row();
            ui.label(tr("Style"));
            ui.horizontal(|ui| {
                changed |= ui.selectable_value(label, false, tr("Value")).changed();
                changed |= ui.selectable_value(label, true, tr("Label (grey)")).changed();
            });
            ui.end_row();
            ui.label(tr("Max. width"));
            changed |= drag(ui, max_width, |d| d.speed(0.5).range(0.0..=f32::INFINITY).clamp_existing_to_range(false).suffix(" mm"))
                .on_hover_text(tr("Longer values are drawn smaller (0 = no limit)")).changed();
            ui.end_row();
            ui.label(tr("Width factor"));
            changed |= drag(ui, width_factor, |d| d.range(openecraft_core::model::WIDTH_FACTOR).clamp_existing_to_range(false).speed(0.01).max_decimals(2))
                .on_hover_text(tr("Width of the letters to their usual width (0.8: narrow lettering)")).changed();
            ui.end_row();
            ui.label(tr("Font"));
            ui.horizontal(|ui| {
                changed |= ui.checkbox(bold, tr("Bold")).changed();
                changed |= ui.checkbox(italic, tr("Italic")).changed();
            });
            ui.end_row();
            ui.label(tr("Angle"));
            changed |= drag(ui, angle, |d| d.speed(1.0).range(-360.0..=360.0).clamp_existing_to_range(false).suffix(" °")).on_hover_text(tr("Counter-clockwise, e.g. 90 for texts running upwards")).changed();
            ui.end_row();
            changed |= color_row(ui, color);
        }
        FormItem::Image { a, b, picture, .. } => {
            changed |= pt(ui, tr("Corner"), a) | pt(ui, tr("Corner"), b);
            ui.label(tr("Picture"));
            ui.vertical(|ui| {
                // Choosing "Own picture" asks for the file; it stays the project logo until one is chosen.
                let mut own = picture.is_some();
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut own, false, tr("Project logo")).on_hover_text(tr("The logo of the project properties, e.g. the customer's"));
                    ui.selectable_value(&mut own, true, tr("Own picture")).on_hover_text(tr("A picture kept in the form, e.g. the company logo"));
                });
                if !own && picture.take().is_some() {
                    changed = true;
                }
                if let Some(pic) = picture {
                    ui.weak(&pic.file.name);
                }
                let choose = own && picture.is_none();
                if ui.button(tr("Choose image…")).clicked() || choose {
                    fu.choose_picture = true;
                }
            });
            ui.end_row();
            ui.label("");
            ui.weak(tr("Fitted into the rectangle keeping its aspect ratio (PNG, JPEG)"));
            ui.end_row();
        }
        }
    });
    changed |= show_editor(ui, items[i].show_mut());
    edit.changed(changed);
    ui.horizontal(|ui| {
        duplicate = ui.button(tr("Duplicate")).clicked();
        delete = icons::text_button(ui, Icon::Delete, tr("Delete")).clicked();
    });
    if duplicate {
        let mut copy = items[i].clone();
        copy.translate(p(2.0, 2.0));
        items.push(copy);
        fu.item = Some(items.len() - 1);
        edit.clicked(true, "duplicate_form_element");
    }
    if delete {
        items.remove(i);
        fu.item = None;
        edit.clicked(true, "delete_form_element");
    }
    edit
}

/// Own colour of an element instead of the frame or text colour; gives whether it changed.
pub fn color_row(ui: &mut egui::Ui, color: &mut Option<[u8; 3]>) -> bool {
    ui.label(tr("Colour"));
    let changed = ui.horizontal(|ui| {
        let mut own = color.is_some();
        let toggled = ui.checkbox(&mut own, tr("Own colour")).changed();
        if toggled {
            *color = own.then_some([200, 30, 30]);
        }
        toggled | color.as_mut().is_some_and(|c| ui.color_edit_button_srgb(c).changed())
    });
    ui.end_row();
    changed.inner
}

/// A placeholder that is empty for the rows of a revision table without revision.
pub const FILLED_EXAMPLE: &str = "{rev.2.name}";

/// Where an element is drawn: only when a text is not empty, only on some page types. Gives whether it changed.
pub fn show_editor(ui: &mut egui::Ui, show: &mut forms::Show) -> bool {
    let mut changed = false;
    egui::CollapsingHeader::new(tr("Shown")).id_salt("itemshow").default_open(!show.is_always()).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(tr("Only when filled"));
            changed |= ui.add(egui::TextEdit::singleline(&mut show.filled).hint_text(FILLED_EXAMPLE).desired_width(160.0))
                .on_hover_text(tr("The element is drawn only when this text with its placeholders is not empty, e.g. the rows of a revision table")).changed();
        });
        ui.label(tr("Only on pages of these types (none ticked: on all)"));
        ui.horizontal_wrapped(|ui| {
            for (key, title) in forms::PAGE_TYPES {
                let mut on = show.page_types.iter().any(|t| t == key);
                if ui.checkbox(&mut on, tr(title)).changed() {
                    changed = true;
                    show.page_types.retain(|t| t != key);
                    if on {
                        show.page_types.push(key.to_string());
                    }
                }
            }
        });
    });
    changed
}

/// The grips and the turning handle of the selected element (screen; `origin`: screen
/// position of the items' origin).
pub fn handles(fu: &FormsUi, items: &[FormItem], (origin, zoom): (Pos2, f32)) -> Handles {
    let Some(item) = fu.item.and_then(|i| items.get(i)) else { return Handles::default() };
    let mut turn = form_grips::turn_handle(item);
    // While turning it turns about where it started.
    if let (Some((t, _)), Some((_, base))) = (&fu.turning, turn) {
        turn = Some((t.pivot, base));
    }
    Handles::new(form_grips::grips(item), turn, 0.0, |q| origin + vec2(q.x, q.y) * zoom)
}

/// Draws the grips and the turning handle of the selected element, the one under the
/// pointer `hover` or dragged filled and larger, and sets the pointer.
pub fn draw_handles(ui: &egui::Ui, fu: &FormsUi, items: &[FormItem], (painter, pal): (&egui::Painter, &Palette), at: (Pos2, f32), hover: Option<Pos2>) {
    let h = handles(fu, items, at);
    let dragging = fu.grip.as_ref().map(|(g, _)| Handle::Grip(g.grip)).or(fu.turning.as_ref().map(|_| Handle::Turn));
    let hover_handle = hover.filter(|_| fu.drag.is_none() && dragging.is_none()).and_then(|s| h.hit(s));
    h.cursor(ui.ctx(), hover_handle, dragging);
    let turning = fu.turning.as_ref().zip(hover).map(|((_, t), s)| (s, t.deg));
    h.draw(painter, (pal.selected, pal.paper), dragging.or(hover_handle), turning);
}

/// Width and height of a rectangle or image and the length of a line, typed to change
/// them; gives whether they changed.
pub fn size_rows(ui: &mut egui::Ui, item: &mut FormItem) -> bool {
    let size = |ui: &mut egui::Ui, v: &mut f32| drag(ui, v, |d| d.range(0.01..=2000.0).clamp_existing_to_range(false).speed(0.5).suffix(" mm")).changed();
    if let FormItem::Line { a, b, .. } = item {
        let mut l = a.dist(*b);
        ui.label(tr("Length"));
        let changed = size(ui, &mut l);
        if changed {
            form_grips::set_length(item, l);
        }
        ui.end_row();
        return changed;
    }
    let Some(r) = form_grips::rect(item).filter(|_| !matches!(item, FormItem::Qr { .. })) else { return false };
    let (mut w, mut h) = (r.width(), r.height());
    ui.label(tr("Width"));
    let cw = size(ui, &mut w);
    ui.end_row();
    ui.label(tr("Height"));
    let ch = size(ui, &mut h);
    ui.end_row();
    if cw || ch {
        form_grips::set_size(item, w, h);
    }
    cw || ch
}

/// Picking and dragging in the editable preview (`origin`: screen position of the
/// items' origin): the turning handle and the grips of the selected element, else the
/// element under the pointer, dragged to move it. Gives whether an element was moved, resized or turned.
pub fn pick(fu: &mut FormsUi, resp: &egui::Response, ui: &egui::Ui, items: &mut [FormItem], origin: egui::Pos2, zoom: f32) -> bool {
    let mut moved = false;
    let to_mm = |s: egui::Pos2| p((s.x - origin.x) / zoom, (s.y - origin.y) / zoom);
    let tol = 6.0 / zoom;
    let nearest = |items: &[FormItem], q: P| {
        items
            .iter()
            .enumerate()
            .map(|(i, it)| (i, it.distance(q)))
            .filter(|(_, d)| *d <= tol)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    };
    if resp.drag_started_by(PointerButton::Primary) {
        if let Some(s) = ui.input(|i| i.pointer.press_origin()) {
            let q = to_mm(s);
            match (fu.item.filter(|i| *i < items.len()), handles(fu, items, (origin, zoom)).hit(s)) {
                (Some(i), Some(Handle::Turn)) => fu.turning = form_grips::start_turn(&items[i]).map(|t| (t.clone(), Turn::new(t.pivot, q))),
                (Some(i), Some(Handle::Grip(g))) => fu.grip = form_grips::grab(&items[i], g).map(|g| (g, None)),
                _ => {
                    fu.item = nearest(items, q);
                    fu.drag = fu.item.map(|_| openecraft_core::symlib::snap(q, 0.5));
                }
            }
        }
    }
    if let (Some(i), Some(q)) = (fu.item.filter(|i| *i < items.len()), resp.interact_pointer_pos().map(to_mm)) {
        if let Some((g, last)) = &mut fu.grip {
            let at = openecraft_core::symlib::snap(q, 0.5);
            if *last != Some(at) {
                form_grips::drag(&mut items[i], g, at);
                *last = Some(at);
                moved = true;
            }
        }
        if let Some((t, turn)) = &mut fu.turning {
            if let Some(deg) = turn.to(ui.input(|i| i.modifiers.alt), t.pivot, q) {
                form_grips::turn(&mut items[i], t, deg);
                moved = true;
            }
        }
    }
    if let (Some(last), Some(i), Some(q)) = (fu.drag, fu.item, resp.interact_pointer_pos().map(to_mm)) {
        let q = openecraft_core::symlib::snap(q, 0.5);
        let d = q - last;
        if (d.x != 0.0 || d.y != 0.0) && i < items.len() {
            items[i].translate(d);
            fu.drag = Some(q);
            moved = true;
        }
    }
    if resp.drag_stopped() {
        fu.drag = None;
        fu.grip = None;
        fu.turning = None;
    }
    if resp.clicked_by(PointerButton::Primary) {
        if let Some(q) = resp.interact_pointer_pos().map(to_mm) {
            fu.item = nearest(items, q);
        }
    }
    moved
}
