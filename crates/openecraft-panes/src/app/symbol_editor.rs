//! Symbol editor: user symbols of the project (graphics, connection points,
//! function), copies of built-in symbols and symbol library files.

use openecraft_ui::icons::{self, Icon};
use openecraft_i18n::{tr, tr_const, tr_fmt};
use crate::editor::{EguiDraw, Palette};
use openecraft_core::geom::{p, P, GRID};
use openecraft_core::grips::symbol as symbol_grips;
use openecraft_core::letter_codes;
use openecraft_core::model::SymbolInst;
use openecraft_core::model::Project;
use openecraft_core::properties::{self, ObjectClass};
use openecraft_core::render::{self, Draw, Ink, VAnchor};
use openecraft_core::symbols::{self, Anchor, BlockAlign, BlockRow, FieldKind, Func, LabelSide, PictureSource, PlcPoint, Prim, PropertyBlock};
use openecraft_core::symlib::{self, Hit, UserPin, UserSymbol, DRAW_SNAP};
use crate::handles::{Handle, Handles, Turn};
use openecraft_canvas::text_host::{Screen, TextHost};
use openecraft_core::text_fields::{self, Format, TextField};
use egui::{pos2, vec2, Key, PointerButton, Pos2, RichText, Sense, Stroke};
use crate::insert_center::{builtin_symbol_tree, CatalogNode, Entry, InsertCenter};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SymTool {
    #[default]
    Select,
    Line,
    Rect,
    Circle,
    Text,
    Pin,
    TagField,
    LabelField,
    AttributeBlock,
    PartPicture,
    /// The texts of the symbol with frames, to place, turn and format them
    /// (`openecraft_canvas::text_host`).
    TextMode,
}

impl SymTool {
    pub const ALL: [(SymTool, &'static str, &'static str); 11] = [
        (SymTool::Select, tr_const!("⬉ Select"), tr_const!("Select and drag elements; the grips of the selected one change its size, its round handle turns it; Del deletes")),
        (SymTool::Line, tr_const!("— Line"), tr_const!("Click start and end point")),
        (SymTool::Rect, tr_const!("☐ Rect"), tr_const!("Click two corners")),
        (SymTool::Circle, tr_const!("○ Circle"), tr_const!("Click centre, then a point on the circle")),
        (SymTool::Text, tr_const!("T Text"), tr_const!("Click to place the text from the field below")),
        (SymTool::Pin, tr_const!("• Connection point"), tr_const!("Click on the 4 mm grid")),
        (SymTool::TagField, tr_const!("Tag field"), tr_const!("Position of the device tag (instead of the tag block)")),
        (SymTool::LabelField, tr_const!("Label field"), tr_const!("Position of the label (terminal number, address …)")),
        (SymTool::AttributeBlock, tr_const!("Attribute block"), tr_const!("Click to place an attribute block with flowing property rows")),
        (SymTool::PartPicture, tr_const!("Part picture"), tr_const!("Click two corners of the area the picture of the device's part fills")),
        (SymTool::TextMode, tr_const!("Text mode"), tr_const!("Shows the texts of the symbol to place, turn and format them (Shift+T); Esc ends")),
    ];
}

pub struct SymbolEditor {
    pub open: bool,
    /// Key of the edited symbol.
    pub sel: Option<String>,
    pub tool: SymTool,
    pub start: Option<P>,
    pub hit: Option<Hit>,
    /// Pointer position of the running drag (symbol coordinates, snapped).
    pub drag: Option<P>,
    /// The grip of the selected element being dragged and the grid point it was last
    /// dragged to.
    pub grip: Option<(symbol_grips::Grab, Option<P>)>,
    /// The selected element being turned.
    pub turning: Option<(symbol_grips::Turning, Turn)>,
    /// Text mode (the tool [`SymTool::TextMode`]).
    pub texts: openecraft_canvas::text_host::TextMode,
    pub text: String,
    /// The part picture (symbol key, graphic index) the fallback image being chosen is for.
    pub picture_target: Option<(String, usize)>,
    /// Pixels per millimetre.
    pub zoom: f32,
    /// Where the symbol origin lies from the middle of the canvas, in pixels.
    pub pan: egui::Vec2,
    /// Where the canvas was drawn last: the room the symbol list, the properties, the tools and the
    /// hint leave (`CANVAS` at the origin before the first frame).
    pub view: egui::Rect,
    /// Where the symbol list was drawn last.
    pub list: egui::Rect,
    /// Where the properties column was drawn last.
    pub props: egui::Rect,
    /// The selected symbol is fitted to the canvas when it is drawn next (its size is known then).
    pub fit_pending: bool,
    /// The search of the built-in symbols to copy (*Copy built-in…*).
    pub copy_query: String,
    /// The tree [`Self::copy_tree`] built last, with the search and the language it was built for.
    copy_cache: Option<(String, openecraft_i18n::Lang, Arc<Vec<CatalogNode>>)>,
    /// Which symbols the list shows.
    pub filter: UsageFilter,
    /// The quick filter of the list: the words its rows must match, as in the Insert center. It finds a symbol for the
    /// moment: emptied when the pane was not shown ([`Self::shown`]).
    pub list_query: String,
    /// The frame the pane was drawn last.
    shown_frame: Option<u64>,
    /// The placements of every symbol ([`symlib::usage_counts`]) at a generation of the project
    /// (`Prj::generation`, which changes with every change, also another project opened): counted again when it
    /// changes, not in every frame.
    pub usage: Option<(u64, std::sync::Arc<std::collections::HashMap<String, usize>>)>,
    /// The choices of *Export as shipped symbol…*.
    pub ship: ShipForm,
}

/// How *Export as shipped symbol…* saves a symbol of the project as a shipped symbol file (roadmap 3.32):
/// `symlib::shipped_symbol` and `openecraft_core::storage::library::shipped_symbol_file`.
#[derive(Clone, Debug, PartialEq)]
pub struct ShipForm {
    /// The standard whose folder the file goes to.
    pub standard: &'static str,
    /// The key of the shipped symbol (empty: the default of the key in the project).
    pub key: String,
    /// The category of the Insert center (none: not chosen yet).
    pub category: Option<symbols::Category>,
    /// The function kind (none: its own, else that of the built-in symbol it copies).
    pub function_kind: Option<openecraft_core::parts::FnKind>,
    /// The symbol the key was typed for.
    pub symbol: String,
}

impl Default for ShipForm {
    fn default() -> Self {
        ShipForm { standard: "general", key: String::new(), category: None, function_kind: None, symbol: String::new() }
    }
}

impl ShipForm {
    /// The standards a symbol is saved to.
    pub const STANDARDS: [&'static str; 3] = ["iec", "nfpa", "general"];
}

/// *Export as shipped symbol…* of the symbol `key`: the standard, the key, the category and the function kind of the file; whether *Export…*
/// was clicked. It stays open while its choices are made; the key typed is forgotten when another symbol is selected.
pub fn ship_menu(ui: &mut egui::Ui, form: &mut ShipForm, key: &str) -> bool {
    if form.symbol != key {
        form.symbol = key.to_string();
        form.key.clear();
    }
    let mut save = false;
    let config = egui::containers::menu::MenuConfig::new().close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    egui::containers::menu::MenuButton::new(tr("Export as shipped symbol…")).config(config).ui(ui, |ui| {
        ui.label(tr("Standard"));
        ui.horizontal(|ui| {
            for standard in ShipForm::STANDARDS {
                ui.selectable_value(&mut form.standard, standard, standard);
            }
        });
        ui.label(tr("Key"));
        ui.add(egui::TextEdit::singleline(&mut form.key).hint_text(symlib::shipped_key_of(key)));
        ui.label(tr("Category"));
        egui::ScrollArea::vertical().id_salt("symed_ship_category").max_height(160.0).show(ui, |ui| {
            for category in symbols::Category::ALL {
                ui.selectable_value(&mut form.category, Some(category), category.title());
            }
        });
        ui.label(tr("Function template"));
        egui::ScrollArea::vertical().id_salt("symed_ship_kind").max_height(160.0).show(ui, |ui| {
            ui.selectable_value(&mut form.function_kind, None, tr("That of the symbol"));
            for kind in openecraft_core::parts::FnKind::ALL {
                ui.selectable_value(&mut form.function_kind, Some(kind), tr(kind.title()));
            }
        });
        ui.weak(tr_fmt!("The file for crates/openecraft-model/library/{}/symbol/ of the source code", form.standard));
        if ui.add_enabled(form.category.is_some(), egui::Button::new(tr("Export…"))).clicked() {
            save = true;
            ui.close();
        }
    });
    save
}

/// Which symbols the list of the symbol editor shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UsageFilter {
    #[default]
    All,
    /// Placed at least once.
    Used,
    /// In the project, placed nowhere.
    Unused,
}

impl UsageFilter {
    pub const ALL: [(UsageFilter, &'static str); 3] = [(UsageFilter::All, tr_const!("All")), (UsageFilter::Used, tr_const!("Used")), (UsageFilter::Unused, tr_const!("Unused"))];

    pub fn shows(self, count: usize) -> bool {
        match self {
            UsageFilter::All => true,
            UsageFilter::Used => count > 0,
            UsageFilter::Unused => count == 0,
        }
    }
}

/// A symbol of the list of the symbol editor.
#[derive(Clone, Debug, PartialEq)]
pub struct ListRow {
    pub key: String,
    pub name: String,
    /// Placements on the pages.
    pub count: usize,
    /// A built-in symbol: read only, copied to be edited.
    pub builtin: bool,
    /// The built-in symbol this one is a copy of (empty: none).
    pub based_on: String,
}

/// The groups of the list of the symbol editor with the symbols `filter` shows and the words of `query` match (name,
/// key, library and the built-in symbol a copy is based on, as the Insert center matches): the project's symbols by
/// library (sorted by library, in the order of the project), then the built-in symbols the pages use, by name. A
/// built-in symbol is only listed while it is placed: the project does not hold it.
pub fn list_groups(prj: &Project, counts: &std::collections::HashMap<String, usize>, filter: UsageFilter, query: &str) -> Vec<(String, Vec<ListRow>)> {
    let count = |key: &str| counts.get(key).copied().unwrap_or(0);
    let center = InsertCenter { query: query.to_string(), ..Default::default() };
    let searching = !query.trim().is_empty();
    let shows = |r: &ListRow, library: &str| {
        let base = builtin_def(&r.based_on).map(|d| (d.name, tr(d.name))).unwrap_or_default();
        !searching || center.matches(&[&r.name, &r.key, library, &r.based_on, base.0, base.1])
    };
    // One pass over the symbols of the project, whatever their number: grouped by library, in the order of the project.
    let mut by_lib: std::collections::BTreeMap<&str, Vec<ListRow>> = std::collections::BTreeMap::new();
    for u in prj.symbols.iter() {
        let rows = by_lib.entry(u.library.as_str()).or_default();
        if filter.shows(count(&u.key)) {
            let r = ListRow { key: u.key.clone(), name: u.name.clone(), count: count(&u.key), builtin: false, based_on: u.based_on.clone() };
            if shows(&r, &u.library) {
                rows.push(r);
            }
        }
    }
    let mut groups: Vec<(String, Vec<ListRow>)> =
        by_lib.into_iter().map(|(lib, rows)| (if lib.is_empty() { "(no library)".to_string() } else { lib.to_string() }, rows)).collect();
    if filter != UsageFilter::Unused {
        let own: std::collections::HashSet<&str> = prj.symbols.iter().map(|u| u.key.as_str()).collect();
        let mut builtin: Vec<ListRow> = counts
            .iter()
            .filter(|(key, n)| **n > 0 && !own.contains(key.as_str()))
            .filter_map(|(key, n)| builtin_def(key).map(|d| ListRow { key: key.clone(), name: tr(d.name).to_string(), count: *n, builtin: true, based_on: String::new() }))
            .filter(|r| shows(r, builtin_def(&r.key).map_or("", |d| d.name)))
            .collect();
        builtin.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.key.cmp(&b.key)));
        groups.push((tr("Built-in symbols").to_string(), builtin));
    }
    groups.retain(|(_, rows)| !rows.is_empty());
    groups
}

impl Default for SymbolEditor {
    fn default() -> Self {
        SymbolEditor { open: false, sel: None, tool: SymTool::Select, start: None, hit: None, drag: None, grip: None, turning: None, texts: Default::default(), text: "Text".into(), picture_target: None, zoom: 12.0, pan: egui::Vec2::ZERO, view: egui::Rect::from_min_size(egui::Pos2::ZERO, CANVAS), list: egui::Rect::NOTHING, props: egui::Rect::NOTHING, fit_pending: false, copy_query: String::new(), copy_cache: None, filter: UsageFilter::All, list_query: String::new(), shown_frame: None, usage: None, ship: ShipForm::default() }
    }
}

/// A node of the built-in symbols in *Copy built-in…*, as the Insert center shows it: the nodes
/// below it, then its symbols, each with the path of nodes and its number as its tooltip. Returns
/// the symbol clicked.
pub fn copy_node(ui: &mut egui::Ui, node: &CatalogNode, path: &[&str], searching: bool) -> Option<&'static symbols::SymbolDef> {
    let mut path = path.to_vec();
    path.push(&node.title);
    let mut picked = None;
    egui::CollapsingHeader::new(format!("{} ({})", node.title, node.count))
        .id_salt(("symed_copy", &node.prefix))
        .default_open(false)
        .open(searching.then_some(true))
        .show(ui, |ui| {
            for child in &node.children {
                picked = picked.or(copy_node(ui, child, &path, searching));
            }
            for (number, entry) in &node.items {
                let Entry::Symbol(key) = entry else { continue };
                let Some(def) = builtin_def(key) else { continue };
                let number = number.as_ref().map(ToString::to_string).unwrap_or_default();
                let tip = path.iter().copied().chain([number.as_str()]).collect::<Vec<_>>().join(" › ");
                if ui.button(tr(def.name)).on_hover_text(tip).clicked() {
                    picked = Some(def);
                }
            }
        });
    picked
}

/// The built-in symbol `key`, found through an index built once (`symbols::builtin` searches the
/// whole library, too slow for every row of an open tree in every frame).
pub fn builtin_def(key: &str) -> Option<&'static symbols::SymbolDef> {
    static INDEX: OnceLock<HashMap<&'static str, &'static symbols::SymbolDef>> = OnceLock::new();
    // Reversed: the first symbol of a key wins, as in `symbols::builtin`.
    INDEX.get_or_init(|| symbols::library().iter().rev().map(|d| (d.key, d)).collect()).get(key).copied()
}

/// Size of the drawing canvas in pixels before it has been drawn.
pub const CANVAS: egui::Vec2 = vec2(400.0, 340.0);

/// The size of the canvas in the room `available` leaves, `reserve` pixels of height kept for what
/// stands below it: all of it (never more, so that it does not cover the properties in a narrow pane).
pub fn canvas_size(available: egui::Vec2, reserve: f32) -> egui::Vec2 {
    vec2(available.x, available.y - reserve).max(egui::Vec2::splat(1.0))
}

/// The width range of the properties column and the width it starts with, in pixels.
pub const PROPS_WIDTH: (f32, f32, f32) = (200.0, 270.0, 600.0);

/// The width of the symbol list.
pub const LIST_WIDTH: f32 = 180.0;
/// The least width the canvas keeps before the properties take more.
const CANVAS_USABLE: f32 = 120.0;

/// The widest the properties column becomes in a pane `available` pixels wide: what the symbol list and
/// a usable canvas leave, but not less than its own least width.
pub fn props_max(available: f32, spacing: f32) -> f32 {
    let (min, _, max) = PROPS_WIDTH;
    (available - LIST_WIDTH - 2.0 * spacing - CANVAS_USABLE).clamp(min, max)
}

impl SymbolEditor {
    /// The pane is drawn in `frame`: after a frame without it (closed, hidden behind another tab) the quick filter of
    /// the list starts empty again and a name not taken over ([`NameDraft`]) is dropped, the name being what it was.
    pub fn shown(&mut self, ctx: &egui::Context, frame: u64) {
        if self.shown_frame.is_some_and(|last| frame > last + 1) {
            self.list_query.clear();
            ctx.data_mut(|d| d.remove_by_type::<NameDraft>());
        }
        self.shown_frame = Some(frame);
    }

    /// The built-in symbols the search of *Copy built-in…* finds, in the tree of the Insert center
    /// ([`builtin_symbol_tree`]); built again only when the search or the language changes, not
    /// in every frame the menu is open.
    pub fn copy_tree(&mut self) -> Arc<Vec<CatalogNode>> {
        let lang = openecraft_i18n::lang();
        if let Some((query, built, tree)) = &self.copy_cache {
            if *query == self.copy_query && *built == lang {
                return tree.clone();
            }
        }
        let center = InsertCenter { query: self.copy_query.clone(), ..Default::default() };
        let tree = Arc::new(builtin_symbol_tree(&center, &[]));
        self.copy_cache = Some((self.copy_query.clone(), lang, tree.clone()));
        tree
    }

    /// Zooms and pans the canvas so that the symbol `u` fills most of it.
    pub fn fit(&mut self, u: &UserSymbol) {
        let b = symbols::bounds_of(&u.prims, u.pins.iter().map(|pin| pin.pos));
        let (w, h) = (b.max.x - b.min.x, b.max.y - b.min.y);
        let view = self.view.size();
        self.zoom = (view.x * 0.8 / w.max(1.0)).min(view.y * 0.8 / h.max(1.0)).clamp(3.0, 60.0);
        self.pan = -vec2(b.min.x + b.max.x, b.min.y + b.max.y) * 0.5 * self.zoom;
    }

    /// True while a drag is running (the symbol is registered when it ends).
    pub fn busy(&self) -> bool {
        self.drag.is_some() || self.grip.is_some() || self.turning.is_some() || self.texts.dragging()
    }

    pub fn stop_drag(&mut self) {
        self.drag = None;
        self.grip = None;
        self.turning = None;
    }

    /// The selected graphic element.
    pub fn selected(&self, u: &UserSymbol) -> Option<usize> {
        match self.hit {
            Some(Hit::Prim(i)) if i < u.prims.len() => Some(i),
            _ => None,
        }
    }

    pub fn set_tool(&mut self, t: SymTool) {
        if t == SymTool::TextMode && self.tool != t {
            self.texts = Default::default();
            self.hit = None;
        }
        self.tool = t;
        self.start = None;
    }
}

/// A change of the symbol library, collected while the pane is drawn and run afterwards ([`run_step`]).
/// The symbol of a step is addressed by its row and key: a list that changed meanwhile refuses the step.
pub enum Step {
    /// Adds a copy of the symbol named "(copy)".
    Copy { index: usize, key: String },
    /// Removes the symbol, which no page uses.
    Remove { index: usize, key: String },
    /// Makes the bitmap the fallback image of the part picture `prim` of the symbol.
    PartPicture { key: String, prim: usize, file: openecraft_core::document::Document },
    /// Adds a new symbol, as the step `command` (`new_user_symbol`, `copy_builtin_symbol`, `create_symbol_from_image`).
    Add { command: &'static str, symbol: Box<UserSymbol> },
    /// Copies the built-in symbol `key` into the project, named `name`, and draws every placement of it with the copy,
    /// so that a change of the copy shows on all of them (`edit_builtin_symbol`, `ops::copy_symbol_for_all`).
    /// Placements on the pages `held` (ids: locked by other users of a shared project) are left as they are, as those
    /// on released pages.
    EditBuiltin { key: String, name: String, held: std::collections::BTreeSet<u64> },
}

fn gone() -> String {
    tr("The symbol is no longer in the library").to_string()
}

/// The symbol at `index` with `key`, else the error of a stale target.
fn symbol_at<'a>(prj: &'a Project, index: usize, key: &str) -> Result<&'a UserSymbol, String> {
    prj.symbols.get(index).filter(|u| u.key == key).ok_or_else(gone)
}

/// Runs `step` as one undo step (`copy_user_symbol`, `remove_user_symbol`, `set_part_picture`, `edit_builtin_symbol`,
/// an `Add` as its `command`), an edit still open committed first; a refused step changes nothing and says why.
/// Gives the key of the symbol the pane shows afterwards (none after a removal) and a message to show, if any.
pub fn run_step(session: &mut crate::session::Session, step: Step) -> Result<(Option<String>, Option<String>), String> {
    let mut shown = None;
    let mut told = None;
    match step {
        Step::Copy { index, key } => super::edit_copy(session, "copy_user_symbol", |prj| {
            let mut copy = symbol_at(prj, index, &key)?.clone();
            copy.name = symlib::unique_name(&prj.symbols, &copy.library, &format!("{} (copy)", copy.name));
            copy.key = symlib::new_key(&prj.symbols, &copy.name);
            copy.sort_key.clear();
            shown = Some(copy.key.clone());
            prj.symbols.push(copy);
            Ok(())
        })?,
        Step::Remove { index, key } => super::edit_copy(session, "remove_user_symbol", |prj| {
            symbol_at(prj, index, &key)?;
            if symlib::usage(prj, &key) > 0 {
                return Err(tr("The symbol is placed in the project").to_string());
            }
            prj.symbols.remove(index);
            Ok(())
        })?,
        Step::PartPicture { key, prim, file } => super::edit_copy(session, "set_part_picture", |prj| {
            let u = prj.symbols.iter_mut().find(|u| u.key == key).ok_or_else(gone)?;
            let Some(Prim::PartPicture { name, data, .. }) = u.prims.get_mut(prim) else {
                return Err(tr("The part picture is no longer in the symbol").to_string());
            };
            *name = file.name;
            *data = file.data;
            shown = Some(key.clone());
            Ok(())
        })?,
        Step::Add { command, symbol } => super::edit_copy(session, command, |prj| {
            shown = Some(symbol.key.clone());
            prj.symbols.push(*symbol);
            Ok(())
        })?,
        Step::EditBuiltin { key, name, held } => super::edit_copy(session, "edit_builtin_symbol", |prj| {
            let done = openecraft_core::ops::copy_symbol_for_all(prj, &key, &name, &held)?;
            told = left_message(&done);
            shown = Some(done.key);
            Ok(())
        })?,
    }
    Ok((shown, told))
}

/// What *Copy into project and edit all N placements* left drawn with the built-in symbol, if anything.
pub fn left_message(done: &openecraft_core::ops::CopiedForAll) -> Option<String> {
    let mut told = Vec::new();
    if done.locked > 0 {
        told.push(tr_fmt!("{} on released pages were left as they are", done.locked));
    }
    if done.held > 0 {
        told.push(tr_fmt!("{} on pages locked by other users were left as they are", done.held));
    }
    (!told.is_empty()).then(|| told.join("\n"))
}

/// The properties of the built-in symbol `def`, placed `count` times: read only, the copies the project has of it,
/// *Copy into project and edit all N placements* and *Place in schematic*.
pub fn builtin_properties(ui: &mut egui::Ui, prj: &Project, def: &symbols::SymbolDef, count: usize) -> Option<Action> {
    let mut action = None;
    ui.label(RichText::new(tr(def.name)).strong());
    ui.weak(def.key);
    crate::editor::symbol_icon(ui, prj, def.key, vec2(160.0, 120.0));
    ui.label(tr("Built-in symbol: read only. Copy it into the project to change it."));
    ui.label(tr_fmt!("Placed {}× in the project", count));
    let copies: Vec<&str> = prj.symbols.iter().filter(|u| u.based_on == def.key).map(|u| u.name.as_str()).collect();
    if !copies.is_empty() {
        ui.label(tr_fmt!("Project copies: {}", copies.join(", ")));
    }
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        let copy = icons::text_button(ui, Icon::SymbolEditor, tr_fmt!("Copy into project and edit all {} placements", count).as_str());
        if copy.on_hover_text(tr("Copies the built-in symbol into the symbols of the project and draws all its placements with the copy, so that a change of the copy shows on them")).clicked() {
            action = Some(Action::EditBuiltin(def.key.to_string(), String::new()));
        }
        if icons::text_button(ui, Icon::Markup, tr("Place in schematic")).clicked() {
            action = Some(Action::Place(def.key.to_string()));
        }
    });
    action
}

/// Whether `a` and `b` are the same symbol, a measure that is not a number too (`==` never finds such a
/// value equal to itself, so that a symbol holding one would be written every frame).
pub fn same_symbol(a: &UserSymbol, b: &UserSymbol) -> bool {
    // Debug writes every float as its own text (NaN, inf, -inf, -0 apart): one that is not a number equals itself there.
    a == b || format!("{a:?}") == format!("{b:?}")
}

/// The symbol at `index` with the key of `after` becomes `after`, as an edit that stays open while the user
/// drags or types: one undo step at the commit after the gesture. A symbol no longer there is refused.
/// In another library it has no place in the manual order yet.
pub fn open_symbol(session: &mut crate::session::Session, index: usize, mut after: UserSymbol) -> Result<(), String> {
    let prj: &Project = &session.prj;
    let now = symbol_at(prj, index, &after.key)?;
    if same_symbol(now, &after) {
        return Ok(());
    }
    if (now.name.trim(), now.library.trim()) != (after.name.trim(), after.library.trim()) && name_taken(prj, &after) {
        return Err(tr_fmt!("Another symbol of the library {} is named {}", after.library.trim(), after.name.trim()));
    }
    if now.library != after.library {
        after.sort_key.clear();
    }
    let mut symbols = prj.symbols.clone();
    symbols[index] = after;
    let op = openecraft_core::engine::TypedOp::set_field(openecraft_core::engine::FieldValue::symbols(prj.symbols.clone()), openecraft_core::engine::FieldValue::symbols(symbols));
    session.apply_ops(vec![openecraft_core::engine::Op::Typed(op)]).map_err(|e| e.to_string())
}

pub enum Action {
    Import,
    Export,
    Place(String),
    /// The symbol at the row and its key.
    Duplicate(usize, String),
    Delete(usize, String),
    /// Save the symbol (key) as a shipped symbol file ([`ShipForm`]).
    SaveShipped(String),
    /// Choose the fallback image of the selected part picture.
    FallbackImage,
    /// Add the new symbol (a step: `new_user_symbol`, `copy_builtin_symbol`).
    Add(&'static str, Box<UserSymbol>),
    /// Copy the built-in symbol (key) under the name (empty: as a copy) and draw its placements with the copy
    /// (`edit_builtin_symbol`).
    EditBuiltin(String, String),
    /// Choose a picture or SVG drawing to make a new symbol of.
    FromImage,
    /// Edit the format of a block property.
    EditFormat(String),
}

/// Whether another symbol of the library of `u` has the name `name` (its key tells them apart, the lists show the
/// name by library).
pub fn name_taken_as(prj: &Project, u: &UserSymbol, name: &str) -> bool {
    prj.symbols.iter().any(|o| o.key != u.key && o.library.trim() == u.library.trim() && o.name.trim() == name.trim())
}

/// [`name_taken_as`] with the name of `u`.
pub fn name_taken(prj: &Project, u: &UserSymbol) -> bool {
    name_taken_as(prj, u, &u.name)
}

/// A name typed into the field of a symbol that another symbol of its library has: not taken over, shown until the time.
#[derive(Clone, Debug, Default)]
pub struct NameDraft {
    pub name: String,
    pub until: f64,
}

/// How long a name another symbol has stays in the field, to be changed, before it is dropped.
pub const NAME_DRAFT_SECONDS: f64 = 3.0;

pub fn symbol_properties(ui: &mut egui::Ui, prj: &Project, u: &mut UserSymbol) {
    ui.label(RichText::new(tr("Symbol")).strong());
    // A name another symbol of the library has is typed into a draft and not taken over ([`open_symbol`] refuses it
    // too); it stays [`NAME_DRAFT_SECONDS`] to be changed, then the name is what it was. A project read with such a
    // name is told.
    let draft_id = ui.scope_id().with(("symbol_name", &u.key));
    let draft = ui.data_mut(|d| d.get_temp::<NameDraft>(draft_id));
    let mut name = draft.as_ref().map_or_else(|| u.name.clone(), |d| d.name.clone());
    let taken = name_taken_as(prj, u, &name);
    if taken {
        ui.add(egui::Label::new(RichText::new(tr("Another symbol of the library has this name")).color(openecraft_ui::style::warning())).wrap());
    }
    egui::Grid::new("symprops_grid").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(tr("Name"));
        // Its own id: the warning above it must not take the focus away by moving it.
        let field = ui.add(egui::TextEdit::singleline(&mut name).id(draft_id.with("field")).desired_width(180.0));
        let taken = name_taken_as(prj, u, &name);
        let now = ui.input(|i| i.time);
        // The time runs from the moment the name is taken, also while the field is being typed in.
        let until = draft.map_or(now + NAME_DRAFT_SECONDS, |d| d.until);
        if taken && now < until {
            ui.data_mut(|d| d.insert_temp(draft_id, NameDraft { name, until }));
            ui.request_repaint_after(std::time::Duration::from_secs_f64(until - now));
        } else {
            ui.data_mut(|d| d.remove::<NameDraft>(draft_id));
            if !taken {
                u.name = name;
            } else if field.has_focus() {
                // The name is what it was again: the field shows it from the next frame.
                field.surrender_focus();
                ui.ctx().request_repaint();
            }
        }
        ui.end_row();
        ui.label(tr("Library"));
        ui.add(egui::TextEdit::singleline(&mut u.library).desired_width(180.0)).on_hover_text(tr("Group in the symbol list, e.g. your company"));
        ui.end_row();
        ui.label(tr("Function"));
        egui::ComboBox::from_id_salt("symfunc").selected_text(u.func.title()).width(180.0).show_ui(ui, |ui| {
            for f in Func::ALL {
                ui.selectable_value(&mut u.func, f, f.title());
            }
        });
        ui.end_row();
        if u.func == Func::Plc && u.plc_channel.is_none() && u.plc_channels.is_empty() {
            ui.label(tr("Signal type"));
            let shown = u.plc_point.unwrap_or(PlcPoint::DigitalInput);
            egui::ComboBox::from_id_salt("symplcpoint").selected_text(shown.title()).width(180.0).show_ui(ui, |ui| {
                for point in PlcPoint::ALL {
                    if ui.selectable_label(shown == point, point.title()).clicked() {
                        u.plc_point = Some(point);
                    }
                }
            });
            ui.end_row();
        }
        ui.label(tr("Identifying letter"));
        ui.add(egui::TextEdit::singleline(&mut u.letter).desired_width(60.0).hint_text(tr("K, Q, MM …")));
        ui.end_row();
        ui.label(tr("Letter-code class"));
        let shown = if u.class.is_empty() { tr("None").to_string() } else { letter_codes::class_title_in(prj, &u.class) };
        egui::ComboBox::from_id_salt("symclass")
            .selected_text(shown)
            .width(180.0)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut u.class, String::new(), tr("None"));
                for (key, title) in letter_codes::classes(prj) {
                    ui.selectable_value(&mut u.class, key, title);
                }
            })
            .response
            .on_hover_text(tr("What its devices are for (IEC 81346-2): gives them the letters of the project's scheme and lets the check compare their tags"));
        ui.end_row();
        ui.label(tr("Default label"));
        ui.add(egui::TextEdit::singleline(&mut u.default_label).desired_width(80.0)).on_hover_text(tr("Terminal number, PLC address, potential name …"));
        ui.end_row();
        ui.label(tr("Default function text"));
        ui.add(egui::TextEdit::multiline(&mut u.default_function_text).desired_width(180.0));
        ui.end_row();
    });
    ui.checkbox(&mut u.show_tag, tr("Show device tag and cross references"));
    ui.collapsing(tr("Default properties"), |ui| {
        let mut changes = Vec::new();
        let width = ui.available_width().min(280.0);
        for (key, value) in &mut u.default_values {
            ui.horizontal_wrapped(|ui| {
                let mut next_key = key.clone();
                let title = properties::valid_key(prj, key).map(|d| d.title_of(key)).unwrap_or_else(|| key.clone());
                if let Some(key) = super::properties_ui::key_picker(ui, prj, &[ObjectClass::Function, ObjectClass::Terminal, ObjectClass::PlcPoint], true, &title) { next_key = key; }
                ui.add(egui::TextEdit::multiline(value).desired_width(width));
                if ui.small_button(tr("Delete")).clicked() { next_key.clear(); }
                if next_key != *key { changes.push((key.clone(), next_key, value.clone())); }
            });
        }
        for (old, new, value) in changes {
            if new.is_empty() || !u.default_values.contains_key(&new) {
                u.default_values.remove(&old);
                if !new.is_empty() { u.default_values.insert(new, value); }
            }
        }
        if let Some(key) = super::properties_ui::key_picker(ui, prj, &[ObjectClass::Function, ObjectClass::Terminal, ObjectClass::PlcPoint], true, tr("Add default property")) { u.default_values.entry(key).or_default(); }
    });
    ui.checkbox(&mut u.show_pin_labels, tr("Show connection point designations"));
    if u.func == Func::Junction {
        ui.checkbox(&mut u.directed_junction, tr("Preserve junction target paths"));
    }
    if matches!(u.func, Func::Aux(_)) {
        ui.checkbox(&mut u.auto_number, tr("Number contacts automatically (13/14, 21/22 …)"));
    }
    if u.func.is_feedthrough() && u.pins.len() >= 2 {
        let mut bridged = u.bridges.contains(&(0, 1));
        if ui.checkbox(&mut bridged, tr("Connection points 1 and 2 are connected inside")).changed() {
            u.bridges.retain(|b| *b != (0, 1));
            if bridged {
                u.bridges.push((0, 1));
            }
        }
    }
    ui.weak(tr_fmt!("Key: {}", u.key));
}

pub fn point_edit(ui: &mut egui::Ui, label: &str, q: &mut P, speed: f32) {
    ui.label(label);
    ui.horizontal(|ui| {
        ui.add(egui::DragValue::new(&mut q.x).speed(speed).prefix("x "));
        ui.add(egui::DragValue::new(&mut q.y).speed(speed).prefix("y "));
    });
    ui.end_row();
}

pub fn pin_contact_directions(ui:&mut egui::Ui,u:&mut UserSymbol,i:usize) {
    ui.label(tr("Side contact directions"));
    let mut mask=u.pin_directions.get(&i).copied().unwrap_or(15);
    ui.horizontal_wrapped(|ui| {
        for (title,bit) in [(tr_const!("Up"),1),(tr_const!("Right"),2),(tr_const!("Down"),4),(tr_const!("Left"),8)] {
            let mut enabled=mask&bit!=0;
            if ui.checkbox(&mut enabled,tr(title)).changed() {if enabled {mask|=bit;} else {mask&=!bit;}}
        }
    });
    if mask==15 {u.pin_directions.remove(&i);} else {u.pin_directions.insert(i,mask);}
}

/// The side the automatic placement tries first for the designation of connection
/// point `i`, in the symbol's own orientation as the editor draws it.
pub fn pin_label_side(ui: &mut egui::Ui, u: &mut UserSymbol, i: usize) {
    use super::drawing_ui::side_title;
    let mut side = u.pin_label_sides.get(&i).copied();
    ui.horizontal(|ui| {
        ui.label(tr("Designation side"))
            .on_hover_text(tr("Side of the connection point designation that the automatic placement tries first; it turns with the symbol, and other texts or wires there still push the designation aside"));
        egui::ComboBox::from_id_salt(("pin_label_side", i)).selected_text(side_title(side)).show_ui(ui, |ui| {
            ui.selectable_value(&mut side, None, side_title(None));
            for x in LabelSide::ALL {
                ui.selectable_value(&mut side, Some(x), side_title(Some(x)));
            }
        });
    });
    match side {
        Some(side) => { u.pin_label_sides.insert(i, side); }
        None => { u.pin_label_sides.remove(&i); }
    }
}

/// The properties of an attribute block; gives the key of a property whose format is to be edited.
pub fn block_properties(ui: &mut egui::Ui, prj: &Project, block: &mut PropertyBlock) -> Option<String> {
    let mut format = None;
    point_edit(ui, tr("Position"), &mut block.pos, 0.1);
    point_edit(ui, tr("Row step"), &mut block.step, 0.1);
    ui.label(tr("Size"));
    ui.add(egui::DragValue::new(&mut block.size).speed(0.1).range(0.5..=20.0).clamp_existing_to_range(false));
    ui.end_row();
    anchor_edit(ui, &mut block.anchor);
    ui.label(tr("Angle"));
    ui.add(egui::DragValue::new(&mut block.angle).range(-360.0..=360.0).clamp_existing_to_range(false));
    ui.end_row();
    ui.label(tr("Flow alignment"));
    egui::ComboBox::from_id_salt("block_align").selected_text(match block.align { BlockAlign::Start => tr("Start"), BlockAlign::Middle => tr("Centre"), BlockAlign::End => tr("End") }).show_ui(ui, |ui| {
        ui.selectable_value(&mut block.align, BlockAlign::Start, tr("Start"));
        ui.selectable_value(&mut block.align, BlockAlign::Middle, tr("Centre"));
        ui.selectable_value(&mut block.align, BlockAlign::End, tr("End"));
    });
    ui.end_row();
    let mut remove = None;
    for (i, row) in block.rows.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            egui::ComboBox::from_id_salt("block_row_kind").selected_text(match row { BlockRow::Property(_) => tr("Property"), BlockRow::Field(_) => tr("Field"), BlockRow::Text(_) => tr("Text") }).show_ui(ui, |ui| {
                if ui.selectable_label(matches!(row, BlockRow::Property(_)), tr("Property")).clicked() { *row = BlockRow::Property("function.manufacturer".into()); }
                if ui.selectable_label(matches!(row, BlockRow::Field(_)), tr("Field")).clicked() { *row = BlockRow::Field(FieldKind::FunctionText); }
                if ui.selectable_label(matches!(row, BlockRow::Text(_)), tr("Text")).clicked() { *row = BlockRow::Text(String::new()); }
            });
        });
        ui.horizontal(|ui| {
            match row {
                BlockRow::Property(key) => {
                    let title = properties::valid_key(prj, key).map(|d| d.title_of(key)).unwrap_or_else(|| key.clone());
                    if let Some(picked) = super::properties_ui::key_picker(ui, prj, &[ObjectClass::Function, ObjectClass::Terminal, ObjectClass::PlcPoint, ObjectClass::Part, ObjectClass::Cable, ObjectClass::Page, ObjectClass::Project], false, &title) { *key = picked; }
                    if super::format_ui::formattable(prj).any(|d| d.key == *key) && ui.small_button(tr("Format…")).on_hover_text(tr("Edits the format of a block property as text or as a list of elements")).clicked() { format = Some(key.clone()); }
                }
                BlockRow::Text(text) => { ui.add(egui::TextEdit::multiline(text).desired_width(140.0)); }
                BlockRow::Field(kind) => {
                    field_kind_combo(ui, ("block_field_kind", i), kind);
                    match kind {
                        FieldKind::Product(levels) => {
                            ui.add(egui::DragValue::new(levels).range(1..=usize::MAX).clamp_existing_to_range(false).speed(1));
                        }
                        FieldKind::Pin(index) => {
                            ui.add(egui::DragValue::new(index).speed(1));
                        }
                        _ => {}
                    }
                }
            }
            if ui.small_button(tr("Delete")).clicked() { remove = Some(i); }
        });
        ui.end_row();
    }
    if let Some(i) = remove { block.rows.remove(i); }
    if ui.button(tr("Add row")).clicked() { block.rows.push(BlockRow::Property("function.manufacturer".into())); }
    ui.end_row();
    format
}

/// The properties of the selected element; gives what the pane is to do: choose the fallback
/// image of a part picture or edit the format of a block property.
pub fn element_properties(ui: &mut egui::Ui, prj: &Project, se: &mut SymbolEditor, u: &mut UserSymbol) -> Option<Action> {
    let mut delete = false;
    let mut choose = false;
    let mut format = None;
    match se.hit {
        Some(Hit::Pin(i)) if i < u.pins.len() => {
            ui.label(RichText::new(tr_fmt!("Connection point {}", i + 1)).strong());
            egui::Grid::new("pinprops").num_columns(2).show(ui, |ui| {
                ui.label(tr("Designation"));
                ui.add(egui::TextEdit::singleline(&mut u.pins[i].label).desired_width(120.0));
                ui.end_row();
                point_edit(ui, tr("Position"), &mut u.pins[i].pos, GRID);
            });
            u.pins[i].pos = symlib::snap(u.pins[i].pos, GRID);
            ui.checkbox(&mut u.pins[i].internal, tr("Internal bridge attachment"));
            if u.func == Func::Junction {
                for target in 0..u.pins.len() {
                    if target == i { continue; }
                    let mut connected = u.bridges.contains(&(i, target)) || u.bridges.contains(&(target, i));
                    if ui.checkbox(&mut connected, tr_fmt!("Path to connection point {}", target + 1)).changed() {
                        u.bridges.retain(|pair| *pair != (i, target) && *pair != (target, i));
                        if connected { u.bridges.push((i, target)); }
                    }
                }
            }
            pin_contact_directions(ui,u,i);
            pin_label_side(ui, u, i);
            if u.domain != openecraft_core::symbols::SymbolDomain::Electrical {
                let mut kind = u.fluid_ports.get(&i).copied();
                egui::ComboBox::from_label(tr("Port function")).selected_text(kind.map_or_else(|| tr("Automatic"), |k| k.title())).show_ui(ui, |ui| {
                    ui.selectable_value(&mut kind, None, tr("Automatic"));
                    for value in openecraft_core::fluid::PortKind::ALL {
                        ui.selectable_value(&mut kind, Some(value), value.title());
                    }
                });
                if let Some(kind) = kind { u.fluid_ports.insert(i, kind); } else { u.fluid_ports.remove(&i); }
            }
            delete = icons::text_button(ui, Icon::Delete, tr("Delete connection point")).clicked();
        }
        Some(Hit::Prim(i)) if i < u.prims.len() => {
            let prim = &mut u.prims[i];
            let kind = match prim {
                Prim::Image { .. } => tr("Image"),
                Prim::PartPicture { .. } => tr("Part picture"),
                Prim::Line { .. } => tr("Line"),
                Prim::Poly { .. } | Prim::Path {..} => tr("Polyline / rectangle"),
                Prim::Circle { .. } => tr("Circle"),
                Prim::Text { .. } => tr("Text"),
                Prim::Field { .. } => tr("Field"),
                Prim::PropertyBlock(_) => tr("Attribute block"),
            };
            ui.label(RichText::new(kind).strong());
            egui::Grid::new("primprops").num_columns(2).show(ui, |ui| {
                size_rows(ui, prim);
                match prim {
                Prim::PropertyBlock(block) => format = block_properties(ui, prj, block),
                Prim::Image { corners, .. } => {
                    for corner in corners {
                        point_edit(ui, tr("Position"), corner, 0.1);
                    }
                }
                Prim::PartPicture { source, name, data, .. } => choose = part_picture_properties(ui, source, name, data),
                Prim::Line { a, b, dashed } => {
                    point_edit(ui, tr("Start"), a, 0.1);
                    point_edit(ui, tr("End"), b, 0.1);
                    ui.label(tr("Dashed"));
                    ui.checkbox(dashed, "");
                    ui.end_row();
                }
                Prim::Poly { pts, closed, fill } | Prim::Path { pts, closed, fill, .. } => {
                    ui.label(tr("Points"));
                    ui.label(pts.len().to_string());
                    ui.end_row();
                    ui.label(tr("Closed / filled"));
                    ui.horizontal(|ui| {
                        ui.checkbox(closed, "");
                        ui.checkbox(fill, "");
                    });
                    ui.end_row();
                }
                Prim::Circle { c, r, fill, .. } => {
                    point_edit(ui, tr("Centre"), c, 0.1);
                    ui.label(tr("Radius"));
                    ui.add(egui::DragValue::new(r).speed(0.1).range(0.1..=100.0).clamp_existing_to_range(false));
                    ui.end_row();
                    ui.label(tr("Filled"));
                    ui.checkbox(fill, "");
                    ui.end_row();
                }
                Prim::Text { pos, text, size, anchor, .. } => {
                    ui.label(tr("Text"));
                    ui.add(egui::TextEdit::singleline(text).desired_width(160.0));
                    ui.end_row();
                    point_edit(ui, tr("Position"), pos, 0.1);
                    ui.label(tr("Size"));
                    ui.add(egui::DragValue::new(size).speed(0.1).range(0.5..=20.0).clamp_existing_to_range(false));
                    ui.end_row();
                    anchor_edit(ui, anchor);
                }
                Prim::Field { kind, pos, size, anchor, angle } => {
                    field_kind_edit(ui, kind);
                    point_edit(ui, tr("Position"), pos, 0.1);
                    ui.label(tr("Size"));
                    ui.add(egui::DragValue::new(size).speed(0.1).range(0.5..=20.0).clamp_existing_to_range(false));
                    ui.end_row();
                    anchor_edit(ui, anchor);
                    ui.label(tr("Angle"));
                    let mut degrees = angle.unwrap_or_default();
                    if ui.add(egui::DragValue::new(&mut degrees).range(-360.0..=360.).clamp_existing_to_range(false)).changed() {
                        *angle = Some(degrees);
                    }
                    ui.end_row();
                }
                }
            });
            match prim {
                Prim::Path { width, color, dashed, .. } => {
                    super::drawing_ui::color_field(ui,color);
                    ui.horizontal(|ui| {
                        ui.label(tr("Width"));
                        ui.add(egui::DragValue::new(width).speed(0.05).range(0.01..=10.).clamp_existing_to_range(false));
                        ui.checkbox(dashed,tr("Dashed"));
                    });
                }
                Prim::Text { angle,color,.. } => {
                    super::drawing_ui::color_field(ui,color);
                    let mut degrees=angle.unwrap_or_default();
                    ui.horizontal(|ui| {
                        ui.label(tr("Angle"));
                        if ui.add(egui::DragValue::new(&mut degrees).range(-360.0..=360.).clamp_existing_to_range(false)).changed() {
                            *angle=Some(degrees);
                        }
                    });
                }
                Prim::Circle { color,.. } => super::drawing_ui::color_field(ui,color),
                Prim::PropertyBlock(block) => super::drawing_ui::color_field(ui, &mut block.color),
                _ => (),
            }
            delete = icons::text_button(ui, Icon::Delete, tr("Delete element")).clicked();
        }
        _ => {
            ui.weak(tr("Click an element in the drawing to edit it."));
        }
    }
    if delete {
        delete_hit(se, u);
    }
    if choose { Some(Action::FallbackImage) } else { format.map(Action::EditFormat) }
}

/// Which part's picture a part picture shows and the image drawn when the part has
/// none; gives whether that image is to be chosen.
pub fn part_picture_properties(ui: &mut egui::Ui, source: &mut PictureSource, name: &mut String, data: &mut openecraft_parts::Shared<String>) -> bool {
    ui.label(tr("Picture of"));
    let title = |s: PictureSource| match s {
        PictureSource::Part(1) => tr("Main part of the device"),
        PictureSource::Part(_) => tr("Part of the device by position"),
        PictureSource::Function => tr("Part of this function"),
    };
    egui::ComboBox::from_id_salt("picture_source").selected_text(title(*source)).show_ui(ui, |ui| {
        ui.selectable_value(source, PictureSource::Part(1), title(PictureSource::Part(1)));
        let n = if let PictureSource::Part(n) = *source { n.max(2) } else { 2 };
        ui.selectable_value(source, PictureSource::Part(n), title(PictureSource::Part(n)));
        ui.selectable_value(source, PictureSource::Function, title(PictureSource::Function));
    });
    ui.end_row();
    if let PictureSource::Part(n) = source {
        if *n != 1 {
            ui.label(tr("Position in the parts list"));
            ui.add(egui::DragValue::new(n).range(2..=99).clamp_existing_to_range(false).speed(0.1));
            ui.end_row();
        }
    }
    ui.label(tr("Without picture"));
    let mut choose = false;
    ui.vertical(|ui| {
        ui.set_max_width(160.0);
        if data.is_empty() {
            ui.weak(tr("None"));
        } else {
            ui.add(egui::Label::new(name.as_str()).truncate());
        }
        choose = ui.button(tr("Choose image…")).on_hover_text(tr("Image drawn when the part has no picture")).clicked();
        if !data.is_empty() && ui.small_button(tr("Remove")).clicked() {
            name.clear();
            *data = Default::default();
        }
    });
    ui.end_row();
    choose
}

/// Width and height of a rectangle or an image and the length of a line, typed to
/// change them.
pub fn size_rows(ui: &mut egui::Ui, prim: &mut Prim) {
    let size = |ui: &mut egui::Ui, v: &mut f32| ui.add(egui::DragValue::new(v).range(0.01..=1000.0).clamp_existing_to_range(false).speed(0.1).suffix(" mm")).changed();
    if let Prim::Line { a, b, .. } = prim {
        let mut l = a.dist(*b);
        ui.label(tr("Length"));
        if size(ui, &mut l) {
            symbol_grips::set_length(prim, l);
        }
        ui.end_row();
        return;
    }
    let Some(f) = symbol_grips::frame(prim) else { return };
    let (mut w, mut h) = (f.r.width(), f.r.height());
    ui.label(tr("Width"));
    let cw = size(ui, &mut w);
    ui.end_row();
    ui.label(tr("Height"));
    let ch = size(ui, &mut h);
    ui.end_row();
    if cw || ch {
        symbol_grips::set_frame_size(prim, w, h);
    }
}

fn field_kind_title(kind: FieldKind) -> &'static str {
    match kind {
        FieldKind::Tag => tr("Device tag"),
        FieldKind::TagName => tr("Device name only"),
        FieldKind::Product(_) => tr("Product designation levels"),
        FieldKind::Label => tr("Label"),
        FieldKind::FunctionText => tr("Function text"),
        FieldKind::Pin(_) => tr("Connection point"),
    }
}

fn field_kind_combo(ui: &mut egui::Ui, id: impl std::hash::Hash + std::fmt::Debug, kind: &mut FieldKind) {
    let product = if let FieldKind::Product(n) = *kind { n } else { 2 };
    let pin = if let FieldKind::Pin(n) = *kind { n } else { 0 };
    egui::ComboBox::from_id_salt(id).selected_text(field_kind_title(*kind)).width(160.0).show_ui(ui, |ui| {
        ui.selectable_value(kind, FieldKind::Tag, tr("Device tag"));
        ui.selectable_value(kind, FieldKind::TagName, tr("Device name only"));
        ui.selectable_value(kind, FieldKind::Product(product), tr("Product designation levels"));
        ui.selectable_value(kind, FieldKind::Label, tr("Label"));
        ui.selectable_value(kind, FieldKind::FunctionText, tr("Function text"));
        ui.selectable_value(kind, FieldKind::Pin(pin), tr("Connection point"));
    });
}

pub fn field_kind_edit(ui: &mut egui::Ui, kind: &mut FieldKind) {
    ui.label(tr("Shows"));
    field_kind_combo(ui, "field_kind", kind);
    ui.end_row();
    match kind {
        FieldKind::Product(levels) => {
            ui.label(tr("Product designation levels"));
            ui.add(egui::DragValue::new(levels).range(1..=usize::MAX).clamp_existing_to_range(false).speed(1));
            ui.end_row();
        }
        FieldKind::Pin(index) => {
            ui.label(tr("Connection point"));
            ui.add(egui::DragValue::new(index).speed(1));
            ui.end_row();
        }
        _ => {}
    }
}

pub fn anchor_edit(ui: &mut egui::Ui, anchor: &mut Anchor) {
    ui.label(tr("Alignment"));
    ui.horizontal(|ui| {
        ui.selectable_value(anchor, Anchor::Left, tr("Left"));
        ui.selectable_value(anchor, Anchor::Center, tr("Centre"));
        ui.selectable_value(anchor, Anchor::Right, tr("Right"));
    });
    ui.end_row();
}

pub fn delete_hit(se: &mut SymbolEditor, u: &mut UserSymbol) {
    match se.hit.take() {
        Some(Hit::Pin(i)) => symlib::remove_pin(u, i),
        Some(Hit::Prim(i)) if i < u.prims.len() => {
            u.prims.remove(i);
        }
        _ => {}
    }
}

pub fn symbol_preview(u: &UserSymbol) -> SymbolInst {
    let mut inst = SymbolInst {
        tag: "-K1".into(), label: if u.default_label.is_empty() { "1".into() } else { u.default_label.clone() },
        function_text: u.default_function_text.clone(), values: u.default_values.clone().into(),
        pins: u.pins.iter().map(|pin| pin.label.clone()).collect(), ..Default::default()
    };
    for prim in &u.prims {
        if let Prim::PropertyBlock(block) = prim {
            for row in &block.rows {
                if let BlockRow::Property(key) = row {
                    inst.values.insert_missing(key.clone(), format!("{{{key}}}"));
                }
            }
        }
    }
    inst
}

/// Wheel, trackpad, two fingers and the pan gesture zoom and pan the canvas; gives
/// whether the canvas is navigated instead of drawn on.
pub fn navigate(ui: &egui::Ui, se: &mut SymbolEditor, resp: &egui::Response) -> bool {
    let gesture = openecraft_ui::nav::read(ui, resp);
    se.pan += gesture.pan;
    let panning = crate::gestures::get(ui.ctx()).dragged(crate::gestures::MouseAction::PanView, resp, ui.input(|i| i.modifiers));
    if panning {
        se.pan += resp.drag_delta();
    }
    if let (true, Some(at)) = (gesture.zooms(), gesture.at) {
        let before = (at - resp.rect.center() - se.pan) / se.zoom;
        se.zoom = (se.zoom * gesture.zoom).clamp(3.0, 60.0);
        se.pan = at - resp.rect.center() - before * se.zoom;
    }
    let navigating = gesture.touch || (panning && resp.dragged_by(PointerButton::Primary));
    if navigating {
        se.stop_drag();
    }
    navigating
}

/// The grips and the turning handle of the selected element (screen).
pub fn handles(se: &SymbolEditor, u: &UserSymbol, to_screen: impl Fn(P) -> Pos2) -> Handles {
    let Some(prim) = se.selected(u).filter(|_| se.tool == SymTool::Select).map(|i| &u.prims[i]) else { return Handles::default() };
    let mut turn = symbol_grips::turn_handle(prim);
    // While turning it turns about where it started.
    if let (Some((t, _)), Some((_, base))) = (&se.turning, turn) {
        turn = Some((t.pivot, base));
    }
    Handles::new(symbol_grips::grips(prim), turn, symbol_grips::frame(prim).map_or(0.0, |f| f.angle), to_screen)
}

pub fn canvas(ui: &mut egui::Ui, se: &mut SymbolEditor, u: &mut UserSymbol, size: egui::Vec2) {
    let pal = Palette::new(ui.visuals().dark_mode);
    let (resp, painter) = ui.allocate_painter(size, Sense::click_and_drag());
    se.view = resp.rect;
    if std::mem::take(&mut se.fit_pending) {
        se.fit(u);
    }
    let rect = resp.rect;
    painter.rect_filled(rect, 4.0, pal.paper);
    let navigating = navigate(ui, se, &resp);
    let origin = rect.center() + se.pan;
    let zoom = se.zoom;
    let to_mm = move |s: egui::Pos2| p((s.x - origin.x) / zoom, (s.y - origin.y) / zoom);
    let to_screen = move |q: P| pos2(origin.x + q.x * zoom, origin.y + q.y * zoom);
    // Grid: millimetres and the 4 mm connection grid.
    let painter = painter.with_clip_rect(rect);
    let (lo, hi) = ((rect.min - origin) / se.zoom, (rect.max - origin) / se.zoom);
    for i in lo.x.floor() as i32..=hi.x.ceil() as i32 {
        let x = origin.x + i as f32 * se.zoom;
        let major = i % GRID as i32 == 0;
        if major || se.zoom >= 8.0 {
            let c = if i == 0 { pal.frame } else if major { pal.grid } else { pal.grid.gamma_multiply(0.35) };
            painter.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], Stroke::new(if i == 0 { 1.0 } else { 0.5 }, c));
        }
    }
    for j in lo.y.floor() as i32..=hi.y.ceil() as i32 {
        let y = origin.y + j as f32 * se.zoom;
        let major = j % GRID as i32 == 0;
        if major || se.zoom >= 8.0 {
            let c = if j == 0 { pal.frame } else if major { pal.grid } else { pal.grid.gamma_multiply(0.35) };
            painter.line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], Stroke::new(if j == 0 { 1.0 } else { 0.5 }, c));
        }
    }
    let ptr = resp.hover_pos().map(to_mm);
    let step = if se.tool == SymTool::Pin || matches!(se.hit, Some(Hit::Pin(_))) && se.tool == SymTool::Select { GRID } else { DRAW_SNAP };
    let snapped = ptr.map(|q| symlib::snap(q, step));

    // Keyboard
    if resp.hovered() || resp.has_focus() {
        let (esc, del) = ui.input(|i| (i.key_pressed(Key::Escape), i.key_pressed(Key::Delete)));
        if esc {
            if se.start.is_some() {
                se.start = None;
            } else {
                se.set_tool(SymTool::Select);
            }
        }
        if del && se.tool != SymTool::TextMode && !ui.ctx().egui_wants_keyboard_input() {
            delete_hit(se, u);
        }
        if ui.input(|i| i.modifiers.shift_only() && i.key_pressed(Key::T)) && !ui.ctx().egui_wants_keyboard_input() {
            se.set_tool(if se.tool == SymTool::TextMode { SymTool::Select } else { SymTool::TextMode });
        }
    }
    if crate::gestures::get(ui.ctx()).clicked(crate::gestures::MouseAction::CancelTool, &resp, ui.input(|i| i.modifiers)) {
        if se.start.is_some() {
            se.start = None;
        } else {
            se.set_tool(SymTool::Select);
        }
    }

    // Mouse (not while fingers navigate)
    let clicked = resp.clicked_by(PointerButton::Primary);
    match (se.tool, snapped) {
        _ if navigating => {}
        (SymTool::Select, _) => select(ui, se, u, &resp, (to_mm, to_screen), (ptr, clicked)),
        (SymTool::TextMode, _) => {
            let screen = Screen { to_screen: &to_screen, to_world: &to_mm };
            let mut host = SymbolTexts { inst: symbol_preview(u), u };
            se.texts.update(&host);
            let out = se.texts.input(ui, &resp, rect, &screen, &mut host, resp.hovered() || resp.has_focus());
            if let Some(click) = out.leave {
                se.set_tool(SymTool::Select);
                se.hit = click.and_then(|q| symlib::hit(u, q, 6.0 / se.zoom));
            }
        }
        (SymTool::Pin, Some(q)) if clicked => {
            add_pin(se, u, q);
        }
        (SymTool::Text, Some(q)) if clicked => {
            let text = if se.text.trim().is_empty() { "Text".to_string() } else { se.text.clone() };
            u.prims.push(Prim::Text { pos: q, text, size: 2.0, anchor: Anchor::Left, angle: None, color:None });
            se.hit = Some(Hit::Prim(u.prims.len() - 1));
        }
        (SymTool::AttributeBlock, Some(q)) if clicked => add_block(se, u, q),
        (SymTool::TagField | SymTool::LabelField, Some(q)) if clicked => {
            let kind = if se.tool == SymTool::TagField { FieldKind::Tag } else { FieldKind::Label };
            u.prims.push(Prim::Field { kind, pos: q, size: 2.2, anchor: Anchor::Left, angle: None });
            se.hit = Some(Hit::Prim(u.prims.len() - 1));
        }
        (SymTool::Line | SymTool::Rect | SymTool::Circle | SymTool::PartPicture, Some(q)) if clicked => match se.start.take() {
            None => se.start = Some(q),
            Some(a) if !a.same(q) => {
                let prim = match se.tool {
                    SymTool::Line => Prim::Line { a, b: q, dashed: false },
                    SymTool::Rect => Prim::Poly { pts: vec![a, p(q.x, a.y), q, p(a.x, q.y)], closed: true, fill: false },
                    SymTool::PartPicture => {
                        let r = openecraft_core::geom::R::from_points(a, q);
                        let corners = [r.min, p(r.max.x, r.min.y), r.max, p(r.min.x, r.max.y)];
                        Prim::PartPicture { source: PictureSource::default(), corners, name: String::new(), data: Default::default() }
                    }
                    _ => Prim::Circle { c: a, r: a.dist(q), fill: false, color:None },
                };
                u.prims.push(prim);
                se.hit = Some(Hit::Prim(u.prims.len() - 1));
            }
            Some(_) => {}
        },
        _ => {}
    }

    // Drawing
    let mut d = EguiDraw { painter: &painter, origin, zoom: se.zoom, pal: &pal, force: None, mirror: None, textures: None, links: Vec::new() };
    let inst = symbol_preview(u);
    render::draw_prims(&mut d, &u.prims, &inst, Ink::Line);
    if let Some(Hit::Prim(i)) = se.hit {
        if let Some(prim) = u.prims.get(i) {
            render::draw_prims(&mut d, std::slice::from_ref(prim), &inst, Ink::Selected);
        }
    }
    if se.tool == SymTool::TextMode {
        let screen = Screen { to_screen: &to_screen, to_world: &to_mm };
        let mut host = SymbolTexts { inst: symbol_preview(u), u };
        se.texts.draw(ui, &painter, &pal, rect, &screen, &mut host);
    } else {
        draw_handles(ui, se, u, &painter, &pal, to_screen, resp.hover_pos());
    }
    for (i, pin) in u.pins.iter().enumerate() {
        let ink = if se.hit == Some(Hit::Pin(i)) { Ink::Selected } else { Ink::Pin };
        d.circle(pin.pos, 0.7, 0.2, ink, false);
        d.text(pin.pos + p(1.0, -0.9), &pin.label, 1.6, Anchor::Left, VAnchor::Middle, Ink::CrossRef);
    }
    // Previews
    let mut g = EguiDraw { painter: &painter, origin, zoom: se.zoom, pal: &pal, force: Some(Ink::Ghost), mirror: None, textures: None, links: Vec::new() };
    if let (Some(a), Some(q)) = (se.start, snapped) {
        match se.tool {
            SymTool::Line => g.line(a, q, 0.25, Ink::Ghost, false),
            SymTool::Rect | SymTool::PartPicture => g.rect(a, q, 0.25, Ink::Ghost, false),
            SymTool::Circle => g.circle(a, a.dist(q), 0.25, Ink::Ghost, false),
            _ => {}
        }
    }
    if let (Some(q), true) = (snapped, se.tool != SymTool::Select) {
        let c = pos2(origin.x + q.x * se.zoom, origin.y + q.y * se.zoom);
        painter.circle_stroke(c, 3.0, Stroke::new(1.0, pal.ghost));
    }
    if let Some(q) = ptr {
        painter.text(rect.left_top() + vec2(6.0, 6.0), egui::Align2::LEFT_TOP, format!("x {:.1}  y {:.1} mm", q.x, q.y), egui::FontId::monospace(11.0), pal.frame);
    }
}

/// The grips and the turning handle of the selected element, the one under the pointer
/// `hover` or dragged filled and larger, and the pointer telling what they do.
pub fn draw_handles(ui: &egui::Ui, se: &SymbolEditor, u: &UserSymbol, painter: &egui::Painter, pal: &Palette, to_screen: impl Fn(P) -> Pos2, hover: Option<Pos2>) {
    let h = handles(se, u, to_screen);
    let dragging = se.grip.as_ref().map(|(g, _)| Handle::Grip(g.grip)).or(se.turning.as_ref().map(|_| Handle::Turn));
    let hover_handle = hover.filter(|_| se.drag.is_none() && dragging.is_none()).and_then(|s| h.hit(s));
    h.cursor(ui.ctx(), hover_handle, dragging);
    let turning = se.turning.as_ref().zip(hover).map(|((_, t), s)| (s, t.deg));
    h.draw(painter, (pal.selected, pal.paper), dragging.or(hover_handle), turning);
}

/// The select tool: the turning handle and the grips of the selected element, else
/// the element or connection point under the pointer, dragged to move it.
pub fn select(ui: &egui::Ui, se: &mut SymbolEditor, u: &mut UserSymbol, resp: &egui::Response, (to_mm, to_screen): (impl Fn(Pos2) -> P + Copy, impl Fn(P) -> Pos2 + Copy), (ptr, clicked): (Option<P>, bool)) {
    let tol = 6.0 / se.zoom;
    if resp.drag_started_by(PointerButton::Primary) {
        if let Some(s) = ui.input(|i| i.pointer.press_origin()) {
            let q = to_mm(s);
            // The turning handle and the grips of the selected element first.
            match (se.selected(u), handles(se, u, to_screen).hit(s)) {
                (Some(i), Some(Handle::Turn)) => se.turning = symbol_grips::start_turn(&u.prims[i]).map(|t| (t.clone(), Turn::new(t.pivot, q))),
                (Some(i), Some(Handle::Grip(g))) => se.grip = symbol_grips::grab(&u.prims[i], g).map(|g| (g, None)),
                _ => {
                    se.hit = symlib::hit(u, q, tol);
                    let step = if matches!(se.hit, Some(Hit::Pin(_))) { GRID } else { DRAW_SNAP };
                    se.drag = se.hit.map(|_| symlib::snap(q, step));
                }
            }
        }
    }
    if let (Some(i), Some(q)) = (se.selected(u), resp.interact_pointer_pos().map(to_mm)) {
        if let Some((g, last)) = &mut se.grip {
            let at = symlib::snap(q, DRAW_SNAP);
            if *last != Some(at) {
                symbol_grips::drag(&mut u.prims[i], g, at);
                *last = Some(at);
            }
        }
        if let Some((t, turn)) = &mut se.turning {
            if let Some(deg) = turn.to(ui.input(|i| i.modifiers.alt), t.pivot, q) {
                symbol_grips::turn(&mut u.prims[i], t, deg);
            }
        }
    }
    if let (Some(last), Some(q)) = (se.drag, resp.interact_pointer_pos().map(to_mm)) {
        let step = if matches!(se.hit, Some(Hit::Pin(_))) { GRID } else { DRAW_SNAP };
        let q = symlib::snap(q, step);
        let d = q - last;
        if d.x != 0.0 || d.y != 0.0 {
            match se.hit {
                Some(Hit::Pin(i)) if i < u.pins.len() => u.pins[i].pos = u.pins[i].pos + d,
                Some(Hit::Prim(i)) if i < u.prims.len() => symlib::translate(&mut u.prims[i], d),
                _ => {}
            }
            se.drag = Some(q);
        }
    }
    if resp.drag_stopped() {
        se.stop_drag();
    }
    if clicked {
        se.hit = ptr.and_then(|q| symlib::hit(u, q, tol));
    }
}

/// The texts, fields and property blocks of the edited symbol in text mode, drawn as on a
/// symbol placed upright (`inst`, [`symbol_preview`]). They have no automatic place to go back
/// to: Discard takes them back to how they were when text mode began.
struct SymbolTexts<'a> {
    u: &'a mut UserSymbol,
    inst: SymbolInst,
}

impl SymbolTexts<'_> {
    fn prim(&mut self, id: u64) -> Option<&mut Prim> {
        self.u.prims.get_mut(id as usize)
    }
}

impl TextHost for SymbolTexts<'_> {
    fn fields(&self) -> Vec<TextField> {
        text_fields::symbol::fields(&self.u.prims, &self.inst)
    }
    fn origin(&self, id: u64) -> P {
        self.u.prims.get(id as usize).map_or(P::default(), text_fields::symbol::origin)
    }
    fn place(&mut self, id: u64, from: P, delta: P) {
        if let Some(prim) = self.prim(id) {
            text_fields::symbol::place(prim, from + delta);
        }
    }
    fn format_of(&self, id: u64) -> Format {
        self.u.prims.get(id as usize).map_or(Format::default(), text_fields::symbol::format_of)
    }
    fn set_format(&mut self, id: u64, f: &Format) {
        if let Some(prim) = self.prim(id) {
            text_fields::symbol::set_format(prim, f);
        }
    }
    fn reset(&mut self, _: u64) {}
    fn resets(&self) -> bool {
        false
    }
    fn grid(&self) -> f32 {
        DRAW_SNAP
    }
    fn keep(&self, id: u64) -> Option<String> {
        self.u.prims.get(id as usize).and_then(|prim| serde_json::to_string(prim).ok())
    }
    fn restore(&mut self, id: u64, kept: &str) {
        if let (Ok(back), Some(prim)) = (serde_json::from_str::<Prim>(kept), self.prim(id)) {
            *prim = back;
        }
    }
}

pub fn add_block(se: &mut SymbolEditor, u: &mut UserSymbol, pos: P) {
    u.prims.push(Prim::PropertyBlock(PropertyBlock {
        rows: vec![BlockRow::Field(FieldKind::FunctionText), BlockRow::Property("part.number".into()), BlockRow::Property("function.manufacturer".into())],
        pos, step: p(0., 3.), size: 2.5, anchor: Anchor::Left, angle: 0., align: BlockAlign::Start, color: None,
    }));
    se.hit = Some(Hit::Prim(u.prims.len() - 1));
}

pub fn add_pin(se: &mut SymbolEditor, u: &mut UserSymbol, pos: P) {
    if !u.pins.iter().any(|pin| pin.pos.same(pos)) {
        u.pins.push(UserPin { pos, label: symlib::next_pin_label(u), internal: false });
        se.hit = Some(Hit::Pin(u.pins.len() - 1));
    }
}

#[cfg(test)]
mod tests;
