//! The backstage view behind the File tab: a left column of pages and commands (new,
//! open, save, import, export, print, info, settings, help, quit) and the page chosen on
//! the right, over the whole window. Esc or the arrow at the top goes back to the
//! workspace.

use super::*;

/// An entry of the backstage's left column: `selected` is the page shown, `highlighted`
/// the entry Up and Down moved to (Enter opens it); its access character `key` at the right, if it has one.
pub fn backstage_entry(ui: &mut egui::Ui, icon: Icon, title: &str, key: Option<char>, selected: bool, highlighted: bool) -> egui::Response {
    let h = crate::style::list_row(ui.spacing());
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), h), egui::Sense::click());
    let enabled = ui.is_enabled();
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, selected, title));
    let v = ui.visuals();
    if selected {
        ui.painter().rect_filled(rect, 3.0, v.selection.bg_fill);
    } else if resp.hovered() || highlighted {
        ui.painter().rect_filled(rect, 3.0, v.widgets.hovered.weak_bg_fill);
    }
    if highlighted || resp.has_focus() {
        ui.painter().rect_stroke(rect.shrink(1.0), 3.0, v.selection.stroke, egui::StrokeKind::Inside);
    }
    let color = if enabled { v.text_color() } else { v.weak_text_color() };
    icons::paint(ui.painter(), egui::Rect::from_center_size(egui::pos2(rect.min.x + 17.0, rect.center().y), egui::Vec2::splat(18.0)), icon, color);
    let font = egui::TextStyle::Button.resolve(ui.style());
    ui.painter().text(egui::pos2(rect.min.x + 34.0, rect.center().y), egui::Align2::LEFT_CENTER, title, font.clone(), color);
    if let Some(key) = key {
        ui.painter().text(egui::pos2(rect.max.x - 10.0, rect.center().y), egui::Align2::RIGHT_CENTER, key, font, v.weak_text_color());
    }
    resp
}

/// What a row of the recent projects was asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowAction {
    Open,
    Pin,
    Forget,
}

/// A row of the recent projects drawn: pointed at, and what was clicked.
pub struct Row {
    pub hovered: bool,
    pub action: Option<RowAction>,
}

/// A recent project as a row of File › Open: its name large, where it is below, the day
/// on the right with the buttons to pin it and to take it from the list.
pub fn recent_row(ui: &mut egui::Ui, r: &crate::recent::Recent, marked: bool) -> Row {
    let h = crate::style::large_row(ui.spacing());
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), h), egui::Sense::click());
    let name = crate::io::short_name(&r.path);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let v = ui.visuals();
    if resp.hovered() || marked {
        ui.painter().rect_filled(rect, 3.0, v.widgets.hovered.weak_bg_fill);
    }
    if resp.has_focus() {
        ui.painter().rect_stroke(rect.shrink(1.0), 3.0, v.selection.stroke, egui::StrokeKind::Inside);
    }
    let painter = ui.painter();
    icons::paint(painter, egui::Rect::from_center_size(egui::pos2(rect.min.x + 19.0, rect.center().y), egui::Vec2::splat(22.0)), Icon::File, v.selection.stroke.color);
    let text_x = rect.min.x + 40.0;
    let right = rect.max.x - 64.0;
    let body = egui::TextStyle::Body.resolve(ui.style());
    let small = egui::FontId::proportional(body.size - 1.0);
    let title = egui::FontId::proportional(body.size + 2.0);
    let clip = egui::Rect::from_x_y_ranges(text_x..=right - 4.0, rect.y_range());
    painter.with_clip_rect(clip).text(egui::pos2(text_x, rect.center().y - 9.0), egui::Align2::LEFT_CENTER, name, title, v.strong_text_color());
    let date = painter.text(egui::pos2(right, rect.center().y + 10.0), egui::Align2::RIGHT_CENTER, &r.date, small.clone(), v.weak_text_color());
    let path_clip = egui::Rect::from_x_y_ranges(text_x..=date.left() - 12.0, rect.y_range());
    painter.with_clip_rect(path_clip).text(egui::pos2(text_x, rect.center().y + 10.0), egui::Align2::LEFT_CENTER, &r.path, small, v.weak_text_color());
    let mut action = resp.clicked().then_some(RowAction::Open);
    // The buttons are drawn on top: their clicks win over the row's.
    let button = |ui: &mut egui::Ui, x: f32, icon: Icon, tip: &str| {
        let at = egui::Rect::from_center_size(egui::pos2(x, rect.center().y), egui::Vec2::splat(22.0));
        ui.put(at, |ui: &mut egui::Ui| icons::button(ui, icon, tip))
    };
    let (pin_icon, pin_tip) = if r.pinned { (Icon::StarFilled, tr("Unpin from the top of the list")) } else { (Icon::Star, tr("Pin to the top of the list")) };
    if (r.pinned || resp.hovered() || marked) && button(ui, rect.max.x - 46.0, pin_icon, pin_tip).clicked() {
        action = Some(RowAction::Pin);
    }
    if (resp.hovered() || marked) && button(ui, rect.max.x - 18.0, Icon::Close, tr("Remove from the list")).clicked() {
        action = Some(RowAction::Forget);
    }
    Row { hovered: resp.hovered(), action }
}

/// The icon of an export: what it puts out.
pub fn export_icon(e: &openecraft_api::Exporter) -> Icon {
    let name: &str = e.name.as_ref();
    match e.extension.to_ascii_lowercase().as_str() {
        _ if name.starts_with("plc") || name == "aml" => Icon::Plc,
        _ if name.starts_with("harness") || name.starts_with("kbl") || name == "nailboard" => Icon::Harness,
        _ if name.starts_with("marking") => Icon::Marking,
        _ if name.starts_with("preplanning") => Icon::Preplanning,
        _ if name == "png_zip" => Icon::Image,
        _ if name == "dictionary" => Icon::Languages,
        _ if name == "device_tags" => Icon::Device,
        _ if name == "manufacturing_package" || name == "copper_bar_program" => Icon::Drill,
        "pdf" | "html" => Icon::Print,
        "svg" | "png" => Icon::Image,
        "dxf" | "dwg" => Icon::Line,
        "gltf" | "stp" | "igs" | "ifc" | "jt" | "x_t" | "sc" => Icon::Cube,
        "csv" | "xlsx" => Icon::Table,
        _ => Icon::Upload,
    }
}

/// An entry of the export page: icon, title and the file type.
pub fn export_entry(ui: &mut egui::Ui, icon: Icon, title: &str, extension: &str) -> egui::Response {
    let size = egui::vec2(330.0, crate::style::large_row(ui.spacing()));
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
    let v = ui.visuals();
    let stroke = if resp.hovered() { v.widgets.hovered.bg_stroke } else { v.widgets.noninteractive.bg_stroke };
    ui.painter().rect(rect, 6.0, v.faint_bg_color, stroke, egui::StrokeKind::Inside);
    icons::paint(ui.painter(), egui::Rect::from_center_size(egui::pos2(rect.min.x + 22.0, rect.center().y), egui::Vec2::splat(24.0)), icon, v.text_color());
    let ext = ui.painter().layout_no_wrap(format!(".{extension}"), egui::TextStyle::Small.resolve(ui.style()), v.weak_text_color());
    let galley = ui.painter().layout(title.to_string(), egui::TextStyle::Small.resolve(ui.style()), v.text_color(), size.x - 60.0 - ext.size().x);
    ui.painter().galley(egui::pos2(rect.min.x + 42.0, rect.center().y - galley.size().y / 2.0), galley, v.text_color());
    ui.painter().galley(egui::pos2(rect.max.x - 8.0 - ext.size().x, rect.center().y - ext.size().y / 2.0), ext, v.weak_text_color());
    resp
}

/// A large square tile with an icon and a title (the templates of File › New).
pub fn tile(ui: &mut egui::Ui, icon: Icon, title: &str) -> egui::Response {
    let size = egui::vec2(120.0, 92.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
    let v = ui.visuals();
    let stroke = if resp.hovered() { v.widgets.hovered.bg_stroke } else { v.widgets.noninteractive.bg_stroke };
    ui.painter().rect(rect, 6.0, v.faint_bg_color, stroke, egui::StrokeKind::Inside);
    icons::paint(ui.painter(), egui::Rect::from_center_size(egui::pos2(rect.center().x, rect.min.y + 32.0), egui::Vec2::splat(32.0)), icon, v.text_color());
    let galley = ui.painter().layout(title.to_string(), egui::TextStyle::Small.resolve(ui.style()), v.text_color(), size.x - 10.0);
    ui.painter().galley(egui::pos2(rect.center().x - galley.size().x / 2.0, rect.min.y + 56.0), galley, v.text_color());
    resp
}

#[cfg(test)]
mod tests;
