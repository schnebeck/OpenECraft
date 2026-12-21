//! Free texts edited in place on the page (#1149): a double-click on a free text opens a text
//! frame over it. Enter or a click beside the frame writes the text as an edit of the page (one
//! undo step once the application commits it), Shift+Enter breaks the line, Esc leaves the text
//! as it was. In text mode the same frame takes the text of a text field of a symbol or wire
//! (`openecraft_core::text_fields`): the value of its property, the core, cable, colour or
//! cross-section of its wire.

use super::{Editor, FieldKey};
use openecraft_core::text_fields;
use egui::{vec2, FontId, Key, KeyboardShortcut, Modifiers, Rect};
use openecraft_core::engine::CopyOnWrite;
use openecraft_core::model::Project;
use std::collections::BTreeSet;

/// A free text being edited on the page.
#[derive(Clone, Debug, PartialEq)]
pub struct TextFrame {
    /// The id of the page of the text.
    pub page: u64,
    /// The id of the text, or of the symbol or wire of `field`.
    pub id: u64,
    /// The text field of a symbol or wire edited (text mode); none: the free text `id`.
    pub field: Option<FieldKey>,
    /// The text as typed so far.
    pub text: String,
    /// The frame is drawn for the first time: it takes the keys, its text selected.
    fresh: bool,
}

/// How the frame ends in a frame of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum End {
    /// Still edited.
    Open,
    /// The text typed is written.
    Write,
    /// The text stays as it was.
    Cancel,
}

/// How the frame ends: `focused` it has the keys, `escape` / `enter` (without Shift) were pressed in
/// this frame of the window, `fresh` it is drawn for the first time (it takes the keys only now).
pub(super) fn end(focused: bool, escape: bool, enter: bool, fresh: bool) -> End {
    if escape {
        End::Cancel
    } else if focused && enter {
        End::Write
    } else if focused || fresh {
        End::Open
    } else {
        // Clicked beside it: the keys went elsewhere.
        End::Write
    }
}

impl Editor {
    /// Opens the text frame on the free text `id` of page `page_i` and selects it; false when that is
    /// no free text of the page.
    pub fn edit_text_in_place(&mut self, prj: &Project, page_i: usize, id: u64) -> bool {
        let Some(pg) = prj.pages.get(page_i) else { return false };
        let Some(t) = pg.texts.iter().find(|t| t.id == id) else { return false };
        self.text_frame = Some(TextFrame { page: pg.id, id, field: None, text: t.text.clone(), fresh: true });
        self.selection = BTreeSet::from([id]);
        true
    }

    /// Opens the text frame on the text field `key` of the symbol or wire `id` of page `page_i`
    /// (text mode); false when the field takes no text.
    pub fn edit_field_in_place(&mut self, prj: &Project, page_i: usize, id: u64, key: FieldKey) -> bool {
        let Some(pg) = prj.pages.get(page_i) else { return false };
        if !text_fields::takes_text(prj, page_i, id, key) {
            return false;
        }
        let text = text_fields::value_of(prj, page_i, id, key);
        self.text_frame = Some(TextFrame { page: pg.id, id, field: Some(key), text, fresh: true });
        true
    }

    /// Writes the text typed in the frame to its free text or text field on page `page_i`
    /// (nothing when it is unchanged) and closes the frame. A text the field does not take
    /// comes back as a message.
    pub fn write_text_frame(&mut self, prj: &mut CopyOnWrite<'_>, page_i: usize) -> Option<String> {
        let frame = self.text_frame.take()?;
        let page = prj.pages.get(page_i).filter(|p| p.id == frame.page)?;
        if let Some(key) = frame.field {
            if text_fields::value_of(prj, page_i, frame.id, key) == frame.text {
                return None;
            }
            return text_fields::set_text(prj.write(), page_i, frame.id, key, &frame.text).err();
        }
        let k = page.texts.iter().position(|t| t.id == frame.id)?;
        if page.texts[k].text != frame.text {
            prj.write_page(page_i).pages[page_i].texts[k].text = frame.text;
        }
        None
    }

    /// Draws the text frame over its text on page `page_i` of the canvas `rect` and ends it as the
    /// keys and the pointer say. A frame of another page or of a text that is gone closes.
    pub(super) fn text_frame_ui(&mut self, ui: &mut egui::Ui, prj: &mut CopyOnWrite<'_>, page_i: usize, rect: Rect) -> Option<String> {
        let Some(frame) = &self.text_frame else { return None };
        let page = &prj.pages[page_i];
        let place = match frame.field {
            Some(key) => self.text_fields.iter().find(|f| f.owner == frame.id && f.key == key).filter(|_| page.id == frame.page).map(|f| (f.bounds, text_fields::format_of(prj, page_i, f.owner, key).size.unwrap_or(2.5))),
            None => page.texts.iter().find(|t| t.id == frame.id).filter(|_| page.id == frame.page).map(|t| (openecraft_core::render::text_bounds(prj, page_i, t), t.size)),
        };
        let Some((bounds, size)) = place else {
            self.text_frame = None;
            return None;
        };
        let font = FontId::proportional((size * 1.4 * self.zoom).clamp(11.0, 40.0));
        let lines = frame.text.lines().count().max(1);
        let min = self.w2s(rect, bounds.min);
        let height = (font.size * 1.3 * lines as f32 + 8.0).max(self.w2s(rect, bounds.max).y - min.y);
        let width = (self.w2s(rect, bounds.max).x - min.x).max(160.0);
        let at = Rect::from_min_size(min - vec2(4.0, 4.0), vec2(width + 8.0, height + 8.0));
        // Enter without Shift, as the key event says (Shift+Enter breaks the line).
        let enter = |e: &egui::Event| matches!(e, egui::Event::Key { key: Key::Enter, pressed: true, modifiers, .. } if !modifiers.shift);
        let (escape, enter) = ui.input(|i| (i.key_pressed(Key::Escape), i.events.iter().any(enter)));
        let mut frame = self.text_frame.take()?;
        let fresh = std::mem::take(&mut frame.fresh);
        let edit = egui::TextEdit::multiline(&mut frame.text)
            .id_salt(("text_frame", frame.page, frame.id))
            .font(font)
            .desired_width(at.width())
            .desired_rows(lines)
            .return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter));
        let output = ui.scope_builder(egui::UiBuilder::new().max_rect(at), |ui| edit.show(ui)).inner;
        if fresh {
            output.response.request_focus();
            let mut state = output.state;
            let all = egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(frame.text.chars().count()));
            state.cursor.set_char_range(Some(all));
            state.store(ui.ctx(), output.response.id);
        }
        let focused = output.response.has_focus();
        match end(focused, escape && (focused || output.response.lost_focus()), enter, fresh) {
            End::Open => {
                self.text_frame = Some(frame);
                None
            }
            End::Cancel => {
                output.response.surrender_focus();
                None
            }
            End::Write => {
                output.response.surrender_focus();
                self.text_frame = Some(frame);
                self.write_text_frame(prj, page_i)
            }
        }
    }
}

#[cfg(test)]
mod tests;
