//! Drawing commands: symbols, wires, texts, shapes; moving and deleting items. Positions are in
//! mm on the A3 page (420 x 297, y downwards) and snap to the 4 mm grid like in the
//! editor.

use crate::builtin::common::*;
use crate::params::{optional, param, Args, Kind, Param};
use crate::{Info, Plugin, Registry};
use super::{add_ctx_commands, info, CtxSpec};

use openecraft_core::fluid::Medium;
use openecraft_core::geom::{p, P, GRID};
use openecraft_core::model::*;
use openecraft_core::ops::{self, PlaceCtx};
use openecraft_core::panel::{self, PanelItem};
use openecraft_core::parts;
use openecraft_core::settings;
use openecraft_core::symbols::{self, Anchor, Func, SymbolRef};
use openecraft_core::symlib::Symbols;
use openecraft_core::arrange::{self, Align};
use openecraft_core::netlist::junctions;
use openecraft_core::{cabledef, conndef, graphics, macro_boxes, placement_ops, render, representation, routing};
use openecraft_core::macros::{self, MacroKind, MacroLibrary};
use openecraft_i18n::{tr, tr_const, tr_fmt};
use serde_json::{json, Value};
use std::collections::BTreeSet;

/// Runs the function `$f` of the command, which changes the page named by the argument `page` and nothing else, as an edit
/// of that page alone (`Ctx::on_pages`: the step costs in proportion to the page, not to the project).
macro_rules! on_its_page {
    ($c:ident, $a:ident, $f:ident) => {{
        if let Ok(i) = page_index($c.project(), $a.req("page")) {
            let id = $c.project().pages[i].id;
            $c.on_pages(&[id]);
        }
        $c.edit(|p| $f(p, $a))
    }};
}
const JUNCTION_POLICY:Param=optional("junction_policy",Kind::Str,tr_const!("Wire junction policy: inherit, explicit or implicit"));
const PLACEMENT_ID: Param = param("id", Kind::Int, tr_const!("Item id of the symbol (list_placements)"));
const SHAPE_POINTS: &str = tr_const!("Points in mm, [[x, y], …], snapped to the grid: line, rectangle and ellipse their two ends or corners; circle, arc and sector the centre, then a point on the circle (the start of an arc); polyline two or more, polygon three or more");
const SHAPE_RADIUS: Param = optional("radius", Kind::Num, tr_const!("Circles, arcs and sectors: radius in mm, towards their point (to the right of the centre without one)"));
const SHAPE_SWEEP: Param = optional("sweep", Kind::Num, tr_const!("Arcs and sectors: angle in degrees, counter-clockwise from the start (negative: clockwise)"));
const SHAPE_ANGLE: Param = optional("angle", Kind::Num, tr_const!("Rectangles and ellipses: rotation about their middle in degrees, counter-clockwise"));
const SHAPE_SPLINE: Param = optional("spline", Kind::Bool, tr_const!("Polylines and polygons: the smooth curve through the points (a spline) instead of straight lines"));
const SHAPE_LINE_TYPE: Param = optional("line_type", Kind::Str, tr_const!("Line type: solid or dashed; a shape draws dash-dot on a layer of that line type"));
const SHAPE_WIDTH: Param = optional("width", Kind::Num, tr_const!("Line width in mm, 0 … 5 (0: the normal line)"));
const SHAPE_COLOR: Param = optional("color", Kind::Str, tr_const!("Colour #RRGGBB (empty: the normal line colour)"));
const SHAPE_FILL: Param = optional("fill", Kind::Bool, tr_const!("Closed shapes: filled"));
const SHAPE_LAYER: Param = optional("layer", Kind::Str, tr_const!("Layer name, as listed (empty: the default layer); without it a new shape lands on the layer for new shapes and a changed one keeps its layer"));
/// The symbols to read from an EPLAN project export (shared with the file tool of the
/// command line).
pub const EPLAN_SYMBOLS: Param = optional("symbols", Kind::Str, tr_const!("Symbols to read from the project export, separated by commas: library/number/variant, or library/number for all its variants; without it the masters its parts' macros could not map that the project has no definition of"));
pub const EPLAN_REFRESH: Param = optional("refresh", Kind::Bool, tr_const!("Without symbols: also read the project's definitions again, replacing them"));

mod texts;
use texts::{copy_text_settings, format_text, list_text_fields, move_text, reset_text};

const TEXT_OWNER: Param = param("id", Kind::Int, tr_const!("Id of the symbol or wire the text belongs to"));
const TEXT_FIELD: Param = param("field", Kind::Str, tr_const!("Text field as list_text_fields names it: tag, prop:<n>, pin:<n>, only_pin, name, cross_reference, contact_image, symbol:<n>, label:<n>, core or cable"));

pub struct Drawing;

impl Plugin for Drawing {
    fn info(&self) -> Info {
        info("drawing", tr_const!("Drawing"), tr_const!("Symbols, wires, texts, cable and connection definitions on schematic pages"))
    }

    fn register(&self, reg: &mut Registry) -> Result<(), String> {
        add_ctx_commands(reg, CTX_COMMANDS)
    }
}

/// The commands that change the project through a [`Ctx`]: typed ops.
pub static CTX_COMMANDS: &[CtxSpec] = &[
    CtxSpec {
        name:"merge_symbol_definitions",
        help:tr_const!("Installs symbol definitions while preserving local revisions and returns a key per input"),
        params:&[param("definitions",Kind::Object,tr_const!("Symbol definitions in an items array"))],
        run: |c, a| c.edit(|p| merge_symbol_definitions(p, a)),
    },
    CtxSpec {
        name:"set_pin_connection_directions",
        help:tr_const!("Sets allowed side contacts of a user symbol connection point"),
        params:&[
            param("symbol",Kind::Str,tr_const!("Symbol key")),
            param("pin",Kind::Int,tr_const!("Zero-based connection point index")),
            param("directions",Kind::Str,tr_const!("Comma-separated up, right, down, left, all, or none")),
        ],
        run: |c, a| c.edit(|p| set_pin_connection_directions(p, a)),
    },
    CtxSpec {
        name: "set_pin_designation_side",
        help: tr_const!("Sets the side the automatic placement tries first for the designation of a user symbol connection point"),
        params: &[
            param("symbol", Kind::Str, tr_const!("Symbol key")),
            param("pin", Kind::Int, tr_const!("Zero-based connection point index")),
            param("side", Kind::Str, tr_const!("left, right, above or below in the symbol's own orientation, or auto")),
        ],
        run: |c, a| c.edit(|p| set_pin_designation_side(p, a)),
    },
    CtxSpec {
        name: "import_ema",
        help: tr_const!("Imports 2D EPLAN window macro variants into the project symbol library"),
        params: &[param("xml", Kind::Str, tr_const!("EPLAN window macro XML"))],
        run: |c, a| c.edit(|p| import_ema(p, a)),
    },
    CtxSpec {
        name: "set_symbol_junction_paths",
        help: tr_const!("Sets physical target paths of a user junction symbol"),
        params: &[
            param("symbol",Kind::Str,tr_const!("Symbol key")),
            param("paths",Kind::Object,tr_const!("Junction paths with links (zero-based pin pairs) and optional directed flag")),
        ],
        run: |c, a| c.edit(|p| set_symbol_junction_paths(p, a)),
    },
    CtxSpec {
        name: "wire_settings",
        help: tr_const!("Shows how wires cross and connect on the pages and whether moving items routes their connections anew, and changes those given"),
        params: &[
            optional("jump", Kind::Str, tr_const!("Wires crossing without connection: none, arc, bridge or gap")),
            optional("jump_wire", Kind::Str, tr_const!("The wire that jumps: vertical or horizontal")),
            optional("tee", Kind::Str, tr_const!("T-connections: dot, large_dot or none")),
            optional("reroute", Kind::Bool, tr_const!("Route the connections of moved items anew: shortest way with the fewest bends and crossings")),
            optional("warn_moved", Kind::Bool, tr_const!("Moving a device leaves its lines and lists a warning per line instead of reconnecting them with corners")),
            optional("source_by", Kind::Str, tr_const!("Source of a connection: placement (the end placed first) or tag_order (the end whose device tag comes first)")),
        ],
        run: |c, a| c.edit(|p| wire_settings(p, a)),
    },
    CtxSpec {
        name: "insert_macro",
        help: tr_const!("Inserts a native macro with its symbol definitions: a window macro on a page as a macro box, a page macro as a new page after it"),
        params: &[
            PAGE,
            param("macro", Kind::Str, tr_const!("Native macro JSON, or a macro library (JSON) with the macro given by name")),
            optional("name", Kind::Str, tr_const!("Macro of the library (default: its only macro)")),
            optional("variant", Kind::Str, tr_const!("Variant of the macro (default: its first)")),
            optional("values", Kind::Object, tr_const!("Macro placeholder values by name")),
            optional("x", Kind::Num, tr_const!("X position in mm (window macros)")),
            optional("y", Kind::Num, tr_const!("Y position in mm, downwards (window macros)")),
        ],
        run: |c, a| c.edit(|p| insert_macro(p, a)),
    },
    CtxSpec {
        name: "update_macro",
        help: tr_const!("Gives every placement (macro box) of a macro in the project the macro's new content, keeping device tags and placeholder values, and lists the pages touched"),
        params: &[
            param("macro", Kind::Str, tr_const!("Native macro JSON, or a macro library (JSON) with the macro given by name")),
            optional("name", Kind::Str, tr_const!("Macro of the library (default: its only macro)")),
        ],
        run: |c, a| c.edit(|p| update_macro(p, a)),
    },
    CtxSpec {
        name: "make_macro",
        help: tr_const!("Returns a native macro made of items of a page (window macro) or of the whole page (page macro), with the symbol definitions, devices, cables and parts it uses"),
        params: &[
            PAGE,
            optional("ids", Kind::Ids, tr_const!("Item ids (default: the whole page as a page macro)")),
            param("name", Kind::Str, tr_const!("Macro name")),
            optional("category", Kind::Str, tr_const!("Category; \" / \" separates its levels, e.g. Motors / Star-delta")),
            optional("description", Kind::Str, tr_const!("Description (page macros: default the page description)")),
        ],
        run: |c, a| make_macro(c.project(), a),
    },
    CtxSpec {
        name: "create_symbol_from_image",
        help: tr_const!("Adds a user symbol showing a picture (PNG, JPEG) or an SVG drawing, sized in mm, with named connection points over it; its insertion point is the top left corner"),
        params: &[
            param("name", Kind::Str, tr_const!("Name of the symbol")),
            param("file", Kind::Str, tr_const!("File name of the picture (.png, .jpg, .svg)")),
            param("data", Kind::Str, tr_const!("Content of the file in base64; an SVG drawing also as its text")),
            param("width", Kind::Num, tr_const!("Width in mm")),
            optional("height", Kind::Num, tr_const!("Height in mm (default: the aspect ratio of the picture)")),
            optional("pins", Kind::Str, tr_const!("Connection points as name:x,y separated by semicolons, in mm from the top left corner, y downwards")),
            optional("library", Kind::Str, tr_const!("Library the symbol is listed under (default: User)")),
        ],
        run: |c, a| c.edit(|p| create_symbol_from_image(p, a)),
    },
    CtxSpec {
        name: "import_eplan_symbol_definitions",
        help: tr_const!("Reads the symbol definitions of an EPLAN project export (PXF) into the project symbol library, so that window macros get their connection points; a definition of the same key is replaced"),
        params: &[param("xml", Kind::Str, tr_const!("EPLAN project export XML (PXF)")), EPLAN_SYMBOLS, EPLAN_REFRESH],
        run: |c, a| c.edit(|p| import_eplan_symbol_definitions(p, a)),
    },
    CtxSpec {
        name: "list_symbols",
        help: tr_const!("Lists the symbols that can be placed, with their connection points relative to the insertion point"),
        params: &[
            optional("query", Kind::Str, tr_const!("Text in the key or name")),
            optional("category", Kind::Str, tr_const!("Category, e.g. coils, contacts, terminals, plc")),
        ],
        run: |c, a| list_symbols(c.project(), a),
    },
    CtxSpec {
        name: "place_symbol",
        help: tr_const!("Places a symbol on a page as a function of its own; place_function draws an existing one once more. Without a tag the next free one is used; auxiliary contacts get the next free contact numbers of their device"),
        params: &[
            PAGE,
            param("symbol", Kind::Str, tr_const!("Symbol key from list_symbols")),
            param("x", Kind::Num, tr_const!("X position in mm")),
            param("y", Kind::Num, tr_const!("Y position in mm (downwards)")),
            ROTATION,
            MIRROR,
            TAG,
            LABEL,
            FUNCTION_TEXT,
            PINS,
        ],
        run: |c, a| c.edit(|p| place_symbol(p, a)),
    },
    CtxSpec {
        name: "place_function",
        help: tr_const!("Draws a function of a device once more, e.g. in single-line or on an overview page: the new symbol shows its data. A function drawn only in single-line takes its multi-line symbol this way. The representation type follows from the page and the symbol. With enclosure instead of page and symbol it places the device of a main function in the panel layout"),
        params: &[
            param("id", Kind::Int, tr_const!("Item id of the symbol of the function or of one of its placements (list_placements)")),
            optional("page", Kind::Str, tr_const!("Page name as shown by list_pages")),
            optional("symbol", Kind::Str, tr_const!("Symbol key from list_symbols")),
            param("x", Kind::Num, tr_const!("X position in mm")),
            param("y", Kind::Num, tr_const!("Y position in mm (downwards)")),
            ROTATION,
            MIRROR,
            optional("enclosure", Kind::Str, super::panel::ENCLOSURE),
            optional("face", Kind::Str, super::panel::FACE),
        ],
        run: |c, a| c.edit(|p| place_function(p, a)),
    },
    CtxSpec {
        name: "move_placement",
        help: tr_const!("Moves a symbol of a device, also to another page: it keeps its id, its tag and its links; wires of the page it leaves stay there. On the same page move_items moves several items"),
        params: &[
            PLACEMENT_ID,
            param("x", Kind::Num, tr_const!("X position in mm")),
            param("y", Kind::Num, tr_const!("Y position in mm (downwards)")),
            optional("page", Kind::Str, tr_const!("Page to move it to (default: its page)")),
        ],
        run: |c, a| c.edit(|p| move_placement(p, a)),
    },
    CtxSpec {
        name: "remove_placement",
        help: tr_const!("Removes a symbol of a device. Where it holds the data of its function, a further placement takes it over; the only placement of a main function is not removed (delete_device deletes the device). It also takes a device out of the panel layout"),
        params: &[param("id", Kind::Int, tr_const!("Item id of the symbol or the panel item (list_placements)"))],
        run: |c, a| c.edit(|p| remove_placement(p, a)),
    },
    CtxSpec {
        name: "link_placement",
        help: tr_const!("Makes a symbol a further placement of a function of its device drawn elsewhere: a single-line or overview symbol, or a drawing in multi-line without wires as its pair cross-reference. With function 0 it becomes a function of its own again"),
        params: &[PLACEMENT_ID, param("function", Kind::Int, tr_const!("Item id of the function it shows; 0: a function of its own"))],
        run: |c, a| c.edit(|p| link_placement(p, a)),
    },
    CtxSpec {
        name: "set_main_function",
        help: tr_const!("Makes a function the main function of its device: its other symbols of a main function become auxiliary"),
        params: &[PLACEMENT_ID],
        run: |c, a| c.edit(|p| set_main_function(p, a)),
    },
    CtxSpec {
        name: "replace_symbol",
        help: tr_const!("Exchanges the symbol of a placement for one with the same number of connection points; the data and the wires stay. update_symbol also takes one with another number"),
        params: &[PLACEMENT_ID, param("symbol", Kind::Str, tr_const!("Symbol key from list_symbols"))],
        run: |c, a| c.edit(|p| replace_symbol(p, a)),
    },
    CtxSpec {
        name: "list_symbol_replacements",
        help: tr_const!("Lists the symbols every one of the given symbols of a page can be exchanged for with update_symbol, with their connection points"),
        params: &[PAGE, param("ids", Kind::Ids, tr_const!("Item ids"))],
        run: |c, a| list_symbol_replacements(c.project(), a),
    },
    CtxSpec {
        name: "copy_symbol_to_project",
        help: tr_const!("Copies the symbol the given symbols of a page are drawn with into the symbols of the project, to be changed in the symbol editor, and draws them with the copy; they must share one symbol"),
        params: &[PAGE, param("ids", Kind::Ids, tr_const!("Item ids"))],
        run: |c, a| c.edit(|p| copy_symbol_to_project(p, a)),
    },
    CtxSpec {
        name: "copy_symbol_for_all",
        help: tr_const!("Copies a symbol into the symbols of the project and draws all its placements with the copy, so that a change of the copy shows on them; placements on released pages stay as they are"),
        params: &[param("symbol", Kind::Str, tr_const!("Symbol key from list_symbols")), optional("name", Kind::Str, tr_const!("Name of the copy"))],
        run: |c, a| c.edit(|p| copy_symbol_for_all(p, a)),
    },
    CtxSpec {
        name: "replace_symbol_for_all",
        help: tr_const!("Draws every placement of a symbol in the project with another symbol, each at its scale, in one step; placements on released and generated pages stay as they are"),
        params: &[param("symbol", Kind::Str, tr_const!("Symbol key from list_symbols")), param("replacement", Kind::Str, tr_const!("Key of the symbol to draw them with, from list_symbols"))],
        run: |c, a| c.edit(|p| replace_symbol_for_all(p, a)),
    },
    CtxSpec {
        name: "place_part",
        help: tr_const!("Places a part on a page: the symbol of its main function with its connection point designations, as a new device the part is assigned to (project parts and the example catalog)"),
        params: &[
            PAGE,
            param("part", Kind::Str, tr_const!("Part number, e.g. GEN.LMP-GN-24")),
            optional("variant", Kind::Str, tr_const!("Symbol to place: an imported EPLAN variant of the part or a symbol of the project with the connection points of a function of the part")),
            param("x", Kind::Num, tr_const!("X position in mm")),
            param("y", Kind::Num, tr_const!("Y position in mm (downwards)")),
            ROTATION,
            MIRROR,
            TAG,
        ],
        run: |c, a| c.edit(|p| place_part(p, a)),
    },
    CtxSpec {
        name: "update_symbol",
        help: tr_const!("Changes a placed symbol; when it moves, connected wire ends follow"),
        params: &[
            PAGE,
            param("id", Kind::Int, tr_const!("Item id")),
            optional("x", Kind::Num, tr_const!("X position in mm")),
            optional("y", Kind::Num, tr_const!("Y position in mm (downwards)")),
            ROTATION,
            MIRROR,
            TAG,
            LABEL,
            FUNCTION_TEXT,
            PINS,
            optional("scale", Kind::Num, tr_const!("Size of a symbol of the symbol library as a factor (1 = as drawn); its texts keep their size and connected wire ends follow")),
            optional("symbol", Kind::Str, tr_const!("Another symbol for it (key from list_symbols): tag, label, function text, connection point designations, properties and parts stay, connected wire ends follow its connection points in their order")),
        ],
        run: |c, a| c.edit(|p| update_symbol(p, a)),
    },
    CtxSpec {
        name: "place_pin_label",
        help: tr_const!("Places the designation of a connection point of a symbol on a side and shifts it; without side and shift it is placed automatically again"),
        params: &[
            PAGE,
            param("id", Kind::Int, tr_const!("Item id")),
            param("pin", Kind::Str, tr_const!("Connection point designation or number (1, 2, …)")),
            optional("side", Kind::Str, tr_const!("left, right, above or below on the page, or auto (default)")),
            optional("dx", Kind::Num, tr_const!("Shift to the right in mm")),
            optional("dy", Kind::Num, tr_const!("Shift downwards in mm")),
        ],
        run: |c, a| c.edit(|p| place_pin_label(p, a)),
    },
    CtxSpec {
        name: "list_points",
        help: tr_const!("Lists the connection points of a symbol's function with their stable ids and logic attributes (designation, description, type, signal and potential type, direction, termination, max_targets, jumper_kinds, potential_transfer, fluid_port_type)"),
        params: &[PAGE, param("id", Kind::Int, tr_const!("Item id"))],
        run: |c, a| list_points(c.project(), a),
    },
    CtxSpec {
        name: "set_point_property",
        help: tr_const!("Sets a logic attribute of a connection point of a symbol's function; it keeps it when the symbol is replaced"),
        params: &[PAGE, param("id", Kind::Int, tr_const!("Item id")), POINT, param("attribute", Kind::Str, tr_const!("Attribute name, see list_points")), param("value", Kind::Str, tr_const!("New value"))],
        run: |c, a| c.edit(|p| set_point_property(p, a, a.req("value"))),
    },
    CtxSpec {
        name: "reset_point_property",
        help: tr_const!("Drops a logic attribute set on a connection point, so that the default of its symbol applies again"),
        params: &[PAGE, param("id", Kind::Int, tr_const!("Item id")), POINT, param("attribute", Kind::Str, tr_const!("Attribute name, see list_points"))],
        run: |c, a| c.edit(|p| set_point_property(p, a, "")),
    },
    CtxSpec {
        name: "place_contact_image",
        help: tr_const!("Places the contact image of a coil, an overload relay or another main function below the symbol, at the bottom of the page or by hand; without place and offsets it goes back to its automatic place"),
        params: &[
            PAGE,
            param("id", Kind::Int, tr_const!("Item id")),
            optional("place", Kind::Str, tr_const!("auto (the place of the project), symbol (below the symbol) or bottom (at the bottom of the page); drops the place by hand")),
            optional("x", Kind::Num, tr_const!("Placed by hand: X offset of its first contact from the insertion point in mm")),
            optional("y", Kind::Num, tr_const!("Placed by hand: Y offset of its first contact from the insertion point in mm")),
        ],
        run: |c, a| c.edit(|p| place_contact_image(p, a)),
    },
    CtxSpec {
        name: "add_wire",
        help: tr_const!("Draws a wire through two or more points"),
        params: &[PAGE, param("points", Kind::Points, tr_const!("Points in mm: [[x, y], …]")),JUNCTION_POLICY],
        run: |c, a| c.edit(|p| add_wire(p, a)),
    },
    CtxSpec {
        name: "connect",
        help: tr_const!("Draws a wire between two connection points, e.g. -K1:A1 to -S1:14 (#id:pin for ambiguous ones, the name for potentials, 1, 2… for points without designation)"),
        params: &[
            PAGE,
            param("from", Kind::Str, tr_const!("Start: device tag and connection point, e.g. -K1:A1")),
            param("to", Kind::Str, tr_const!("End: device tag and connection point, e.g. -S1:14")),
            optional("via", Kind::Points, tr_const!("Points in between: [[x, y], …]")),
            JUNCTION_POLICY,
        ],
        run: |c, a| c.edit(|p| connect(p, a)),
    },
    CtxSpec {
        name: "update_wire",
        help: tr_const!("Changes the properties of a wire"),
        params: &[
            PAGE,
            param("id", Kind::Int, tr_const!("Item id")),
            optional("number", Kind::Str, tr_const!("Wire number (kept when renumbering)")),
            optional("hide_labels", Kind::Bool, tr_const!("Hide automatic wire and cable labels")),
            optional("labels", Kind::Object, tr_const!("Placed wire labels")),
            JUNCTION_POLICY,
            optional("color", Kind::Str, tr_const!("Wire colour, e.g. BU (empty = from the potential definition)")),
            optional("cross_section", Kind::Str, tr_const!("Cross section, e.g. 1.5 mm² (empty = from the potential definition)")),
            optional("wire_type", Kind::Str, tr_const!("Wire type")),
            CLASS,
            optional("cable", Kind::Str, tr_const!("Cable tag")),
            optional("core", Kind::Str, tr_const!("Cable core")),
            optional("bezier_offsets", Kind::Points, tr_const!("Two Bézier handle offsets from the wire ends in mm; empty to straighten")),
            optional("core_offset", Kind::Points, tr_const!("Offset of the core designation from its automatic place, one point [dx, dy] in mm (no point = automatic)")),
            optional("cable_offset", Kind::Points, tr_const!("Offset of the cable tag shown at the wire from its automatic place, one point [dx, dy] in mm (no point = automatic)")),
            optional("medium", Kind::Str, tr_const!("Hoses / pipes: medium (compressed_air, vacuum, hydraulic_oil, water, coolant, lubricant, gas, steam, product; empty = project default)")),
            optional("length", Kind::Num, tr_const!("Hoses / pipes: length in m")),
        ],
        run: |c, a| c.edit(|p| update_wire(p, a)),
    },
    CtxSpec {
        name: "add_text",
        help: tr_const!("Adds a text to a page"),
        params: &[
            PAGE,
            param("x", Kind::Num, tr_const!("X position in mm")),
            param("y", Kind::Num, tr_const!("Y position in mm (downwards)")),
            param("text", Kind::Str, tr_const!("Text; placeholders such as {page} or {prop:Name} are filled in when drawn")),
            optional("size", Kind::Num, tr_const!("Text height in mm (default 3.5)")),
            optional("angle", Kind::Num, tr_const!("Rotation in degrees, counter-clockwise (90 reads from bottom to top)")),
            optional("align", Kind::Str, tr_const!("Horizontal alignment: left, center or right")),
            optional("valign", Kind::Str, tr_const!("Which line the position is on: top (first), middle or bottom (last)")),
            optional("width", Kind::Num, tr_const!("Wrap width in mm (0: no wrapping)")),
            optional("width_factor", Kind::Num, tr_const!("Width of the letters to their usual width, 0.1 … 10 (0.8: narrow lettering; default 1)")),
            optional("bold", Kind::Bool, tr_const!("Bold")),
            optional("italic", Kind::Bool, tr_const!("Italic")),
            optional("underline", Kind::Bool, tr_const!("Underline")),
            optional("frame", Kind::Bool, tr_const!("Border around the text")),
            optional("background", Kind::Bool, tr_const!("Opaque background in the paper colour")),
            optional("link", Kind::Str, tr_const!("Hyperlink (URL)")),
            optional("path_function", Kind::Bool, tr_const!("Path function text: function text of the functions in its column that have none")),
        ],
        run: |c, a| c.edit(|p| add_text(p, a)),
    },
    CtxSpec {
        name: "update_text",
        help: tr_const!("Changes a text (only the given properties)"),
        params: &[
            PAGE,
            param("id", Kind::Int, tr_const!("Id of the text")),
            optional("text", Kind::Str, tr_const!("Text; placeholders such as {page} or {prop:Name} are filled in when drawn")),
            optional("x", Kind::Num, tr_const!("X position in mm")),
            optional("y", Kind::Num, tr_const!("Y position in mm (downwards)")),
            optional("size", Kind::Num, tr_const!("Text height in mm (default 3.5)")),
            optional("angle", Kind::Num, tr_const!("Rotation in degrees, counter-clockwise (90 reads from bottom to top)")),
            optional("align", Kind::Str, tr_const!("Horizontal alignment: left, center or right")),
            optional("valign", Kind::Str, tr_const!("Which line the position is on: top (first), middle or bottom (last)")),
            optional("width", Kind::Num, tr_const!("Wrap width in mm (0: no wrapping)")),
            optional("width_factor", Kind::Num, tr_const!("Width of the letters to their usual width, 0.1 … 10 (0.8: narrow lettering; default 1)")),
            optional("bold", Kind::Bool, tr_const!("Bold")),
            optional("italic", Kind::Bool, tr_const!("Italic")),
            optional("underline", Kind::Bool, tr_const!("Underline")),
            optional("frame", Kind::Bool, tr_const!("Border around the text")),
            optional("background", Kind::Bool, tr_const!("Opaque background in the paper colour")),
            optional("link", Kind::Str, tr_const!("Hyperlink (URL)")),
            optional("path_function", Kind::Bool, tr_const!("Path function text: function text of the functions in its column that have none")),
        ],
        run: |c, a| c.edit(|p| update_text(p, a)),
    },
    CtxSpec {
        name: "set_shape_arrows",
        help: tr_const!("Sets the arrow heads at the start and the end of a line, arc, polyline or open spline (only the given ends)"),
        params: &[
            PAGE,
            param("id", Kind::Int, tr_const!("Id of the shape")),
            optional("start", Kind::Str, tr_const!("Arrow at the start: none, open, closed or filled")),
            optional("end", Kind::Str, tr_const!("Arrow at the end: none, open, closed or filled")),
        ],
        run: |c, a| on_its_page!(c, a, set_shape_arrows),
    },
    CtxSpec {
        name: "set_shape_line_type",
        help: tr_const!("Sets the line type of a shape and the length of its pattern (only the given values)"),
        params: &[
            PAGE,
            param("id", Kind::Int, tr_const!("Id of the shape")),
            optional("line_type", Kind::Str, tr_const!("Name of the line type as list_line_types shows it; empty: the line type of the layer")),
            optional("pattern_length", Kind::Num, tr_const!("Length of one pattern in mm; 0: the length of the line type")),
        ],
        run: |c, a| on_its_page!(c, a, set_shape_line_type),
    },
    CtxSpec {
        name: "get_shape_segments",
        help: tr_const!("Lists the segment table of a shape: its points with their coordinates, the straight segments between them with length and angle, and the start and end angle of an arc or a sector"),
        params: &[PAGE, param("id", Kind::Int, tr_const!("Id of the shape"))],
        run: |c, a| {
            let i = page_index(c.project(), a.req("page"))?;
            let s = shape_of(&c.project().pages[i], a)?;
            Ok(segments_json(s))
        },
    },
    CtxSpec {
        name: "set_shape_point",
        help: tr_const!("Moves a point of the segment table of a shape: an end of a line or a point of a polyline alone; the centre moves the whole shape, a corner of a rectangle keeps the opposite corner, the arc ends of an arc set its radius and angles"),
        params: &[
            PAGE,
            param("id", Kind::Int, tr_const!("Id of the shape")),
            param("point", Kind::Int, tr_const!("Number of the point as get_shape_segments lists it, from 1")),
            param("x", Kind::Num, tr_const!("X position in mm")),
            param("y", Kind::Num, tr_const!("Y position in mm (downwards)")),
        ],
        run: |c, a| on_its_page!(c, a, set_shape_point),
    },
    CtxSpec {
        name: "set_shape_segment",
        help: tr_const!("Gives a straight segment of a line, polyline, polygon or spline a length and an angle (only the given values) by moving its end point"),
        params: &[
            PAGE,
            param("id", Kind::Int, tr_const!("Id of the shape")),
            param("segment", Kind::Int, tr_const!("Number of the segment as get_shape_segments lists it, from 1")),
            optional("length", Kind::Num, tr_const!("Length in mm on the page")),
            optional("angle", Kind::Num, tr_const!("Angle in degrees, counter-clockwise, 0 pointing right")),
        ],
        run: |c, a| on_its_page!(c, a, set_shape_segment),
    },
    CtxSpec {
        name: "set_arc_angles",
        help: tr_const!("Sets the start and the end angle of an arc or a sector (only the given ones); the centre, the radius and the direction stay"),
        params: &[
            PAGE,
            param("id", Kind::Int, tr_const!("Id of the shape")),
            optional("start", Kind::Num, tr_const!("Start angle in degrees, counter-clockwise, 0 pointing right")),
            optional("end", Kind::Num, tr_const!("End angle in degrees, counter-clockwise, 0 pointing right")),
        ],
        run: |c, a| on_its_page!(c, a, set_arc_angles),
    },
    CtxSpec {
        name: "insert_shape_point",
        help: tr_const!("Splits a segment of a polyline, polygon or spline at its middle with a new point"),
        params: &[
            PAGE,
            param("id", Kind::Int, tr_const!("Id of the shape")),
            param("segment", Kind::Int, tr_const!("Number of the segment as get_shape_segments lists it, from 1")),
        ],
        run: |c, a| on_its_page!(c, a, insert_shape_point),
    },
    CtxSpec {
        name: "remove_shape_point",
        help: tr_const!("Removes a point of a polyline, polygon or spline; two points of an open one and three of a closed one stay"),
        params: &[
            PAGE,
            param("id", Kind::Int, tr_const!("Id of the shape")),
            param("point", Kind::Int, tr_const!("Number of the point as get_shape_segments lists it, from 1")),
        ],
        run: |c, a| on_its_page!(c, a, remove_shape_point),
    },
    CtxSpec {
        name: "list_line_types",
        help: tr_const!("Lists the line types of the project: the built-in ones and those of its line-type table"),
        params: &[],
        run: |c, _| Ok(line_types_json(c.project())),
    },
    CtxSpec {
        name: "set_line_type",
        help: tr_const!("Adds a line type to the line-type table of the project, or changes the one of the name"),
        params: &[
            param("name", Kind::Str, tr_const!("Name of the line type")),
            optional("pattern", Kind::Str, tr_const!("One pattern in mm, separated by spaces: above 0 a stroke, below 0 a gap, 0 a dot, e.g. 6 -1.2 0.4 -1.2")),
            optional("length", Kind::Num, tr_const!("Length in mm one pattern is drawn at; 0: the sum of the pattern")),
            optional("color_index", Kind::Int, tr_const!("AutoCAD colour index (1 to 255) of the lines without a colour of their own; 0: none")),
            optional("projection", Kind::Str, tr_const!("How the pattern lies on an outline: segment (anew at every corner) or continuous")),
        ],
        run: |c, a| c.edit(|p| set_line_type(p, a)),
    },
    CtxSpec {
        name: "remove_line_type",
        help: tr_const!("Removes a line type from the line-type table; its shapes and layers keep the look older versions draw"),
        params: &[param("name", Kind::Str, tr_const!("Name of the line type"))],
        run: |c, a| {
            c.edit(|p| {
                let users = graphics::remove_line_type(p, a.req("name"))?;
                let mut out = line_types_json(p);
                out["users"] = json!(users);
                Ok(out)
            })
        },
    },
    CtxSpec {
        name: "set_layer_line_type",
        help: tr_const!("Sets the line type of a layer"),
        params: &[
            param("layer", Kind::Str, tr_const!("Layer name")),
            param("line_type", Kind::Str, tr_const!("Name of the line type as list_line_types shows it")),
        ],
        run: |c, a| c.edit(|p| set_layer_line_type(p, a)),
    },
    CtxSpec {
        name: "add_shape",
        help: tr_const!("Draws a shape on a page: a line, rectangle, circle, ellipse, arc, sector, polyline or polygon; returns the shape with its id"),
        params: &[
            PAGE,
            param("kind", Kind::Str, tr_const!("Kind of shape: line, rectangle, circle, ellipse, arc, sector, polyline or polygon")),
            param("points", Kind::Points, SHAPE_POINTS),
            SHAPE_RADIUS,
            SHAPE_SWEEP,
            SHAPE_ANGLE,
            SHAPE_SPLINE,
            SHAPE_LINE_TYPE,
            SHAPE_WIDTH,
            SHAPE_COLOR,
            SHAPE_FILL,
            SHAPE_LAYER,
        ],
        run: |c, a| on_its_page!(c, a, add_shape),
    },
    CtxSpec {
        name: "update_shape",
        help: tr_const!("Changes the points and the pen of a shape (only the given properties); the kind stays"),
        params: &[
            PAGE,
            param("id", Kind::Int, tr_const!("Item id")),
            optional("points", Kind::Points, SHAPE_POINTS),
            SHAPE_RADIUS,
            SHAPE_SWEEP,
            SHAPE_ANGLE,
            SHAPE_SPLINE,
            SHAPE_LINE_TYPE,
            SHAPE_WIDTH,
            SHAPE_COLOR,
            SHAPE_FILL,
            SHAPE_LAYER,
        ],
        run: |c, a| on_its_page!(c, a, update_shape),
    },
    CtxSpec {
        name: "move_layer",
        help: tr_const!("Moves a layer before another layer; the order is the one of the layer list"),
        params: &[
            param("layer", Kind::Str, tr_const!("Layer name")),
            optional("before", Kind::Str, tr_const!("Layer to put it before; without it: at the end")),
        ],
        run: |c, a| {
            c.edit(|prj| {
                graphics::move_layer(prj, a.req("layer"), a.str("before"))?;
                Ok(layers_json(prj))
            })
        },
    },
    CtxSpec {
        name: "move_symbol",
        help: tr_const!("Moves a symbol of the project library before another symbol of its library in the Insert center; only sort keys change"),
        params: &[
            param("symbol", Kind::Str, tr_const!("Key of a project symbol (list_symbols)")),
            optional("before", Kind::Str, tr_const!("Symbol to put it before; without it: at the end of its library")),
        ],
        run: |c, a| {
            c.edit(|prj| {
                prj.symbols.move_symbol(a.req("symbol"), a.str("before"))?;
                let library = prj.symbols.iter().find(|s| s.key == a.req("symbol")).map(|s| s.library.clone()).unwrap_or_default();
                let order: Vec<&str> = prj.symbols.library_order(&library).into_iter().map(|i| prj.symbols[i].key.as_str()).collect();
                Ok(json!({ "library": library, "symbols": order }))
            })
        },
    },
    CtxSpec {
        name: "rename_layer",
        help: tr_const!("Renames a layer together with the layer of its items"),
        params: &[param("layer", Kind::Str, tr_const!("Layer name")), param("name", Kind::Str, tr_const!("New name"))],
        run: |c, a| {
            c.edit(|prj| {
                let (old, new) = (a.req("layer"), a.req("name"));
                if let Some(problem) = graphics::layer_problem(prj, old) {
                    return Err(problem);
                }
                if let Some(problem) = graphics::layer_rename_problem(&graphics::layer_names(prj), old, new) {
                    return Err(tr(problem).to_string());
                }
                graphics::rename_layer(prj, old, new);
                Ok(layers_json(prj))
            })
        },
    },
    CtxSpec {
        name: "remove_layer",
        help: tr_const!("Removes a layer; its items move to the default layer"),
        params: &[param("layer", Kind::Str, tr_const!("Layer name"))],
        run: |c, a| {
            c.edit(|prj| {
                if let Some(problem) = graphics::layer_problem(prj, a.req("layer")) {
                    return Err(problem);
                }
                graphics::remove_layer(prj, a.req("layer"));
                Ok(layers_json(prj))
            })
        },
    },
    CtxSpec {
        name: "move_items",
        help: tr_const!("Moves symbols, wires and texts; connected wire ends follow"),
        params: &[
            PAGE,
            param("ids", Kind::Ids, tr_const!("Item ids")),
            param("dx", Kind::Num, tr_const!("Distance in X (mm)")),
            param("dy", Kind::Num, tr_const!("Distance in Y (mm)")),
            optional("keep_connections", Kind::Bool, tr_const!("Keep the connections (default): attached wires stretch, moved wires stay on the connection points and wires they end at; false leaves them")),
        ],
        run: |c, a| on_its_page!(c, a, move_items),
    },
    CtxSpec {
        name: "move_wire_end",
        help: tr_const!("Moves one end of a wire: it leaves what it is connected to and connects to what it meets; the wire stays square"),
        params: &[
            PAGE,
            param("id", Kind::Int, tr_const!("Item id")),
            param("end", Kind::Str, tr_const!("The end: from or to")),
            param("x", Kind::Num, tr_const!("X position in mm")),
            param("y", Kind::Num, tr_const!("Y position in mm (downwards)")),
        ],
        run: |c, a| on_its_page!(c, a, move_wire_end),
    },
    CtxSpec {
        name: "align_items",
        help: tr_const!("Aligns symbols, texts and graphics to a common edge or centre; connected wire ends follow"),
        params: &[
            PAGE,
            param("ids", Kind::Ids, tr_const!("Item ids")),
            param("align", Kind::Str, tr_const!("left, center, right, top, middle or bottom")),
        ],
        run: |c, a| on_its_page!(c, a, align_items),
    },
    CtxSpec {
        name: "distribute_items",
        help: tr_const!("Distributes symbols, texts and graphics evenly between the first and the last one"),
        params: &[PAGE, param("ids", Kind::Ids, tr_const!("Item ids")), optional("vertical", Kind::Bool, tr_const!("Distribute vertically (default horizontally)"))],
        run: |c, a| on_its_page!(c, a, distribute_items),
    },
    CtxSpec {
        name: "place_interruption_texts",
        help: tr_const!("Places the name and the cross reference of interruption points on a side of the arrow, or by hand at an offset from the insertion point"),
        params: &[
            PAGE,
            param("ids", Kind::Ids, tr_const!("Ids of interruption points")),
            optional("side", Kind::Str, tr_const!("auto, above, below, left or right; drops the texts placed by hand")),
            optional("label_x", Kind::Num, tr_const!("Name placed by hand: X offset from the insertion point in mm")),
            optional("label_y", Kind::Num, tr_const!("Name placed by hand: Y offset from the insertion point in mm")),
            optional("xref_x", Kind::Num, tr_const!("Cross reference placed by hand: X offset from the insertion point in mm")),
            optional("xref_y", Kind::Num, tr_const!("Cross reference placed by hand: Y offset from the insertion point in mm")),
            optional("label_angle", Kind::Num, tr_const!("Name: rotation in degrees counter-clockwise (90 reads from bottom to top); without offsets, 90 or 270 on a vertical point lays it along the conductor, another angle turns it about its anchor")),
            optional("xref_angle", Kind::Num, tr_const!("Cross reference: rotation in degrees counter-clockwise (90 reads from bottom to top); without offsets, 90 or 270 on a vertical point lays it along the conductor, another angle turns it about its anchor")),
            optional("along", Kind::Bool, tr_const!("true: turn both texts along the conductor of a vertical point (needs side auto, drops texts placed by hand); false: horizontal again")),
        ],
        run: |c, a| c.edit(|p| place_interruption_texts(p, a)),
    },
    CtxSpec {
        name: "copy_items",
        help: tr_const!("Copies items several times at a fixed distance with the data of their devices (parts, cables, terminal strips, PLC cards); devices get new tags, terminals new numbers"),
        params: &[
            PAGE,
            param("ids", Kind::Ids, tr_const!("Item ids")),
            optional("count", Kind::Int, tr_const!("Number of copies (default 1)")),
            param("dx", Kind::Num, tr_const!("Distance in X (mm)")),
            param("dy", Kind::Num, tr_const!("Distance in Y (mm)")),
        ],
        run: |c, a| c.edit(|p| copy_items(p, a)),
    },
    CtxSpec {
        name: "delete_items",
        help: tr_const!("Deletes symbols, wires, texts and shapes"),
        params: &[PAGE, param("ids", Kind::Ids, tr_const!("Item ids"))],
        run: |c, a| c.edit(|p| delete_items(p, a)),
    },
    CtxSpec {
        name: "bring_to_front",
        help: tr_const!("Brings symbols, texts, pictures and shapes to the front of the others of their kind"),
        params: &[PAGE, param("ids", Kind::Ids, tr_const!("Item ids"))],
        run: |c, a| c.edit(|p| restack(p, a, true)),
    },
    CtxSpec {
        name: "send_to_back",
        help: tr_const!("Sends symbols, texts, pictures and shapes to the back of the others of their kind"),
        params: &[PAGE, param("ids", Kind::Ids, tr_const!("Item ids"))],
        run: |c, a| c.edit(|p| restack(p, a, false)),
    },
    CtxSpec {
        name: "route",
        help: tr_const!("Connects two connection points with wires routed around symbols and other wires"),
        params: &[
            PAGE,
            param("from", Kind::Str, tr_const!("Connection point TAG:PIN, e.g. -K1:A1")),
            param("to", Kind::Str, tr_const!("Connection point TAG:PIN, e.g. -K1:A1")),
            JUNCTION_POLICY,
        ],
        run: |c, a| c.edit(|p| route(p, a)),
    },
    CtxSpec {
        name: "autoconnect",
        help: tr_const!("Draws wires between free connection points of symbols that face each other, and to the free arms of T-junctions and corners"),
        params: &[PAGE, optional("ids", Kind::Ids, tr_const!("Ids of symbols and connection symbols (default: all symbols of the page)"))],
        run: |c, a| c.edit(|p| autoconnect(p, a)),
    },
    CtxSpec {
        name: "preview_core_labels",
        help: tr_const!("Previews page-local cable core label alignment without changing the project"),
        params: &[PAGE, param("id", Kind::Int, tr_const!("Cable definition id")), optional("before", Kind::Bool, tr_const!("Above or left of the definition line (default: true)")), optional("gap", Kind::Num, tr_const!("Clearance in mm, from 0.5 to 10 (default: 0.8)"))],
        run: |c, a| preview_core_labels(c.project(), a),
    },
    CtxSpec {
        name: "align_core_labels",
        help: tr_const!("Aligns core labels only when the preview has no placement conflicts; replaces manual core label positions"),
        params: &[PAGE, param("id", Kind::Int, tr_const!("Cable definition id")), optional("before", Kind::Bool, tr_const!("Above or left of the definition line (default: true)")), optional("gap", Kind::Num, tr_const!("Clearance in mm, from 0.5 to 10 (default: 0.8)"))],
        run: |c, a| c.edit(|p| align_core_labels(p, a)),
    },
    CtxSpec {
        name: "list_text_fields",
        help: tr_const!("Lists the texts of the symbols and wires of a page as text mode shows them, empty ones too: the field name, its text, its area in mm and its settings"),
        params: &[PAGE, optional("id", Kind::Int, tr_const!("Only the texts of this symbol or wire"))],
        run: |c, a| list_text_fields(c.project(), a),
    },
    CtxSpec {
        name: "move_text",
        help: tr_const!("Moves a text of a symbol or wire by an offset in mm, as dragging it in text mode does"),
        params: &[PAGE, TEXT_OWNER, TEXT_FIELD, optional("dx", Kind::Num, tr_const!("Offset to the right in mm")), optional("dy", Kind::Num, tr_const!("Offset downwards in mm"))],
        run: |c, a| on_its_page!(c, a, move_text),
    },
    CtxSpec {
        name: "format_text",
        help: tr_const!("Sets the text height, bold, italic, alignment, angle, layer or box width of a text of a symbol or wire, as far as the text keeps them"),
        params: &[
            PAGE,
            TEXT_OWNER,
            TEXT_FIELD,
            optional("size", Kind::Num, tr_const!("Text height in mm, 0.5 to 100")),
            optional("bold", Kind::Bool, tr_const!("Bold letters")),
            optional("italic", Kind::Bool, tr_const!("Italic letters")),
            optional("align", Kind::Str, tr_const!("Alignment: left, center or right")),
            optional("angle", Kind::Num, tr_const!("Angle in degrees, counter-clockwise")),
            optional("layer", Kind::Str, tr_const!("Layer name, as listed (empty: the default layer)")),
            optional("box_width", Kind::Num, tr_const!("Width of the text box in mm, the text wraps at it (0: as wide as the text)")),
        ],
        run: |c, a| on_its_page!(c, a, format_text),
    },
    CtxSpec {
        name: "reset_text",
        help: tr_const!("Takes a text of a symbol or wire back to its automatic place and settings"),
        params: &[PAGE, TEXT_OWNER, TEXT_FIELD],
        run: |c, a| on_its_page!(c, a, reset_text),
    },
    CtxSpec {
        name: "copy_text_settings",
        help: tr_const!("Gives symbols of the same kind the places and settings of all texts of one symbol, as Apply to selection in text mode does"),
        params: &[PAGE, param("id", Kind::Int, tr_const!("Id of the symbol whose texts are the example")), param("ids", Kind::Ids, tr_const!("Ids of the symbols that take its settings"))],
        run: |c, a| on_its_page!(c, a, copy_text_settings),
    },
    CtxSpec {
        name: "preview_cable_definition",
        help: tr_const!("Previews crossed wires and free cable cores without changing assignments"),
        params: &[PAGE, param("points", Kind::Points, tr_const!("Start and end point of the line")), optional("cable", Kind::Str, tr_const!("Cable tag, e.g. -W1"))],
        run: |c, a| preview_cable_definition(c.project(), a),
    },
    CtxSpec {
        name: "apply_cable_definition",
        help: tr_const!("Assigns crossed wires only when enough cores are free and no existing assignment conflicts"),
        params: &[PAGE, param("id", Kind::Int, tr_const!("Object id"))],
        run: |c, a| c.edit(|p| apply_cable_definition(p, a)),
    },
    CtxSpec {
        name: "add_cable_definition",
        help: tr_const!("Draws a cable definition line; the wires it crosses become cores of the cable (a new cable when none is given or the tag is not one of a cable yet)"),
        params: &[
            PAGE,
            param("points", Kind::Points, tr_const!("Start and end point of the line")),
            optional("cable", Kind::Str, tr_const!("Cable tag, e.g. -W1")),
        ],
        run: |c, a| c.edit(|p| add_cable_definition(p, a)),
    },
    CtxSpec {
        name: "add_connection_definition",
        help: tr_const!("Places a connection definition point on a wire; the connection takes its number, colour, cross-section and connection class"),
        params: &[
            PAGE,
            param("x", Kind::Num, tr_const!("X position in mm")),
            param("y", Kind::Num, tr_const!("Y position in mm (downwards)")),
            optional("number", Kind::Str, tr_const!("Wire number")),
            optional("color", Kind::Str, tr_const!("Wire colour, e.g. BU")),
            optional("cross_section", Kind::Str, tr_const!("Cross-section, e.g. 1.5 mm²")),
            CLASS,
        ],
        run: |c, a| c.edit(|p| add_connection_definition(p, a)),
    },
    CtxSpec {
        name: "place_definition_point",
        help: tr_const!("Places a connection definition point on a wire by its id and the share of its length from its start; the connection takes its number, colour, cross-section and connection class"),
        params: &[
            PAGE,
            param("line", Kind::Int, tr_const!("Id of the wire")),
            optional("t", Kind::Num, tr_const!("Share of the wire's length from its start, 0 to 1")),
            optional("from", Kind::Str, tr_const!("With line 0: the connection point the connection starts from, <symbol id>:<pin index>")),
            optional("to", Kind::Str, tr_const!("With line 0: the connection point the connection leads to, <symbol id>:<pin index>")),
            optional("number", Kind::Str, tr_const!("Wire number")),
            optional("color", Kind::Str, tr_const!("Wire colour, e.g. BU")),
            optional("cross_section", Kind::Str, tr_const!("Cross-section, e.g. 1.5 mm²")),
            CLASS,
        ],
        run: |c, a| c.edit(|p| place_definition_point(p, a)),
    },
    CtxSpec {
        name: "add_t_junction",
        help: tr_const!("Places a directed T-junction where three wires meet: it names the device the two wires of the connection start from (the source) and the order of their targets, instead of the schematic order"),
        params: &[
            PAGE,
            param("x", Kind::Num, tr_const!("X position in mm")),
            param("y", Kind::Num, tr_const!("Y position in mm (downwards)")),
            optional("direction", Kind::Str, tr_const!("Direction of the stem: left, right, up or down (default: from the wires there)")),
            VARIANT,
            DOT,
            AUTOCONNECT,
        ],
        run: |c, a| c.edit(|p| add_t_junction(p, a)),
    },
    CtxSpec {
        name: "add_corner",
        help: tr_const!("Places a corner: two wires meet there at a right angle, and connection points facing its arms are wired to it"),
        params: &[
            PAGE,
            param("x", Kind::Num, tr_const!("X position in mm")),
            param("y", Kind::Num, tr_const!("Y position in mm (downwards)")),
            ARMS,
            AUTOCONNECT,
        ],
        run: |c, a| c.edit(|p| add_corner(p, a)),
    },
    CtxSpec {
        name: "add_crossing",
        help: tr_const!("Places a directed crossing where two wires cross: it connects them, and each end of its line is wired straight on first and to one arm across second"),
        params: &[
            PAGE,
            param("x", Kind::Num, tr_const!("X position in mm")),
            param("y", Kind::Num, tr_const!("Y position in mm (downwards)")),
            LINE,
            optional("variant", Kind::Int, tr_const!("1: the upper / left end of the line goes across to the right / lower arm · 2: to the left / upper arm (default 2)")),
            DOT,
            AUTOCONNECT,
        ],
        run: |c, a| c.edit(|p| add_crossing(p, a)),
    },
    CtxSpec {
        name: "add_bridge",
        help: tr_const!("Places a bridge where four wires meet: the connection comes in at one side and goes to the three others, the opposite side first, then the left / upper, then the right / lower"),
        params: &[
            PAGE,
            param("x", Kind::Num, tr_const!("X position in mm")),
            param("y", Kind::Num, tr_const!("Y position in mm (downwards)")),
            optional("direction", Kind::Str, tr_const!("Side the connection comes from: left, right, up or down (default up)")),
            DOT,
            AUTOCONNECT,
        ],
        run: |c, a| c.edit(|p| add_bridge(p, a)),
    },
    CtxSpec {
        name: "update_connection_symbol",
        help: tr_const!("Changes a T-junction (direction, variant, representation), a corner (arms), a crossing (line, variant, representation) or a bridge (direction, representation)"),
        params: &[
            PAGE,
            param("id", Kind::Int, tr_const!("Item id")),
            optional("direction", Kind::Str, tr_const!("T-junction: direction of the stem; bridge: side the connection comes from (left, right, up or down)")),
            VARIANT,
            DOT,
            ARMS,
            LINE,
        ],
        run: |c, a| c.edit(|p| update_connection_symbol(p, a)),
    },
    CtxSpec {
        name: "list_connection_symbols",
        help: tr_const!("Lists the T-junctions, corners, crossings and bridges with their routing and the wires of their connection"),
        params: &[optional("page", Kind::Str, tr_const!("Page name (default: all pages)"))],
        run: |c, a| list_connection_symbols(c.project(), a),
    },
];

const POINT: Param = param("point", Kind::Str, tr_const!("Connection point: its designation, or #id for its stable id"));

const ARMS: Param = optional("arms", Kind::Str, tr_const!("The two arms of a corner, vertical and horizontal, e.g. down left (default: from the wires there, else down right)"));

const AUTOCONNECT: Param = optional("autoconnect", Kind::Bool, tr_const!("Draw wires to the connection points facing its free arms"));

const LINE: Param = optional("line", Kind::Str, tr_const!("The straight line of a crossing: vertical or horizontal (default vertical)"));

const VARIANT: Param = optional(
    "variant",
    Kind::Int,
    tr_const!("1: from the left / upper arm straight to the other arm, then to the stem · 2: the same from the right / lower arm · 3: from the stem to the left / upper arm, then to the other · 4: from the stem to the right / lower arm first (default 3)"),
);

const DOT: Param = optional("dot", Kind::Bool, tr_const!("Draw the junction as a connection dot; its routing stays"));

const ROTATION: Param = optional("rotation", Kind::Int, tr_const!("Rotation in degrees clockwise: 0, 90, 180 or 270"));

const MIRROR: Param = optional("mirror", Kind::Bool, tr_const!("Mirror the symbol"));

const TAG: Param = optional("tag", Kind::Str, tr_const!("Device tag, e.g. -K1; missing structure identifiers come from the page or a structure box at the point (-K1 on a page at +MP is +MP-K1)"));

const CLASS: Param = optional("class", Kind::Str, tr_const!("Connection class (empty = none): colour, cross-section and wire type where none is set"));
/// The value of the parameter `class` when given: a connection class of the project or empty.
fn class_arg(prj: &Project, a: &Args) -> Result<Option<String>, String> {
    let Some(v) = a.str("class").map(str::trim) else { return Ok(None) };
    if !v.is_empty() && prj.connection_class(v).is_none() {
        return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No connection class {}", v)));
    }
    Ok(Some(v.to_string()))
}
const LABEL: Param = optional("label", Kind::Str, tr_const!("Label: terminal number, PLC address or potential name; for a terminal 3@2 is number 3 on level 2, set on the symbol"));

const FUNCTION_TEXT: Param = optional("function_text", Kind::Str, tr_const!("Function text"));

const PINS: Param = optional("pins", Kind::Str, tr_const!("Connection point designations, comma separated, e.g. 13,14"));

fn func_name(f: Func) -> &'static str {
    match f {
        Func::Main { .. } => "main",
        Func::Aux(_) => "auxiliary",
        Func::Terminal => "terminal",
        Func::Plc => "plc",
        Func::Plug(_) => "plug",
        Func::Potential => "potential",
        Func::Interruption => "interruption",
        Func::Overview => "overview",
        Func::Auxiliary => "auxiliary",
        Func::Junction => "junction",
        Func::Graphic => "graphic",
        Func::Connection => "device_connection",
    }
}

fn symbol_def(prj: &Project, key: &str) -> Result<SymbolRef, String> {
    prj.symbol(key).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown symbol: {}", key)))
}

fn rotation(a: &Args) -> Result<Option<u8>, String> {
    match a.int("rotation") {
        None => Ok(None),
        Some(deg) if deg % 90 == 0 => Ok(Some((deg / 90).rem_euclid(4) as u8)),
        Some(_) => Err(tr("The rotation must be 0, 90, 180 or 270").to_string()),
    }
}

fn snapped(x: f32, y: f32) -> P {
    p(x, y).snap(GRID)
}

/// A coordinate for messages: huge values in exponent form.
fn mm(v: f64) -> String {
    if v.is_finite() && v.abs() < 1e6 {
        format!("{}", v as f32)
    } else {
        format!("{v:e}")
    }
}

/// The position `x` / `y` as given (mm) on the paper of the page, snapped to the grid.
fn on_page(prj: &Project, page: usize, x: f64, y: f64) -> Result<P, String> {
    on_paper(prj, page, x, y).map(|q| q.snap(GRID))
}

/// The position `x` / `y` as given (mm) on the paper of the page.
fn on_paper(prj: &Project, page: usize, x: f64, y: f64) -> Result<P, String> {
    let (w, h) = openecraft_core::frame::of_page(prj, page).size();
    let inside = |v: f64, max: f32| v.is_finite() && (0.0..=f64::from(max)).contains(&v);
    if inside(x, w) && inside(y, h) {
        Ok(p(x as f32, y as f32))
    } else {
        Err(tr_fmt!("Position {} / {} mm lies outside the page ({} x {} mm)", mm(x), mm(y), w, h))
    }
}

/// A number parameter as sent (not rounded to `f32`).
fn num(a: &Args, name: &str) -> Option<f64> {
    a.value(name).and_then(Value::as_f64)
}

/// The points of a parameter as sent.
fn raw_points(a: &Args, name: &str) -> Vec<[f64; 2]> {
    let pt = |v: &Value| Some([v.get(0)?.as_f64()?, v.get(1)?.as_f64()?]);
    a.value(name).and_then(Value::as_array).map(|list| list.iter().filter_map(pt).collect()).unwrap_or_default()
}

/// Everything on the page still lies on its paper (after moving or copying).
fn inside_page(prj: &Project, page: usize) -> bool {
    let (w, h) = openecraft_core::frame::of_page(prj, page).size();
    let ok = |q: P| q.x.is_finite() && q.y.is_finite() && (0.0..=w).contains(&q.x) && (0.0..=h).contains(&q.y);
    let pg = &prj.pages[page];
    pg.symbols.iter().all(|s| ok(s.pos)) && pg.texts.iter().all(|t| ok(t.pos)) && pg.wires.iter().all(|wi| ok(wi.a) && ok(wi.b))
}

fn pin_list(text: &str) -> Vec<String> {
    text.split(',').map(|s| s.trim().to_string()).collect()
}

/// Applies the optional symbol parameters shared by `place_symbol` and `update_symbol`, besides
/// those of [`apply_function_params`].
fn apply_symbol_params(s: &mut SymbolInst, a: &Args) -> Result<(), String> {
    if let Some(rot) = rotation(a)? {
        s.rot = rot;
    }
    if let Some(m) = a.value("mirror").and_then(Value::as_bool) {
        s.mirror = m;
    }
    if let Some(pins) = a.str("pins") {
        s.pins = pin_list(pins);
    }
    Ok(())
}

/// Applies the label and the function text, data of the function: `s` is no further placement;
/// a label that touches the level of a terminal is given by [`terminal_label`] instead.
fn apply_function_params(s: &mut SymbolInst, a: &Args, terminal: bool) {
    let own = s.own_level().is_some();
    let by_key = |l: &str| terminal && (openecraft_core::strips::parse_key(l).1.is_some() || own);
    if let Some(l) = a.str("label").filter(|l| !by_key(l)) {
        s.label = l.into();
    }
    if let Some(t) = a.str("function_text") {
        s.function_text = t.into();
    }
}

/// The label given for a terminal symbol where it touches its level goes through
/// `panel::set_terminal_key`: one with a level (`3@2`) as its key, a bare one of a terminal
/// with a level of its own as its designation (the level stays). Any other is set as it is.
fn terminal_label(prj: &mut Project, page: usize, id: u64, a: &Args) -> Result<(), String> {
    let Some(label) = a.str("label") else { return Ok(()) };
    let Some(s) = prj.pages[page].symbols.iter().find(|s| s.id == id) else { return Ok(()) };
    let key = match (openecraft_core::strips::parse_key(label).1, s.own_level()) {
        (Some(_), _) => label.to_string(),
        (None, Some(own)) => openecraft_core::strips::key_of(label, Some(own)),
        (None, None) => return Ok(()),
    };
    let tag = s.tag.clone();
    panel::set_terminal_key(prj, &tag, id, &key).map(|_| ())
}

fn wire_policy(value:&str)->Result<Option<bool>,String> {
    match value.trim().to_ascii_lowercase().as_str() {
        "inherit"=>Ok(None),"explicit"=>Ok(Some(true)),"implicit"=>Ok(Some(false)),
        _=>Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown wire junction policy: {}",value))),
    }
}

fn push_path(prj: &mut Project, page: usize, pts: &[P],explicit_junctions:Option<bool>) -> Vec<u64> {
    let before = routing::shapes(&prj.pages[page]);
    let mut ids = Vec::new();
    for seg in pts.windows(2).filter(|s| !s[0].same(s[1])) {
        let id = prj.new_id();
        prj.pages[page].wires.push(Wire { id, a: seg[0], b: seg[1],explicit_junctions, ..Default::default() });
        ids.push(id);
    }
    ops::cleanup_wires(&mut prj.pages[page]);
    // A wire drawn in line with another joins it; the ids are those of the wires now.
    let joins = routing::join_changed(&prj.symbol_table(), &mut prj.pages[page], &before);
    let mut now: Vec<u64> = Vec::new();
    for id in ids.into_iter().map(|id| routing::joined_into(&joins, id)) {
        if !now.contains(&id) { now.push(id); }
    }
    now
}

/// A connection point found on a page: its position, the symbol and its number of
/// connection points.
#[derive(Clone, Copy)]
struct PinAt {
    pos: P,
    symbol: u64,
    pins: usize,
}

/// Position of a connection point `TAG:PIN` / `#ID:PIN` / `POTENTIAL:PIN` on a page, of a
/// terminal also `TAG:TERMINAL:PIN` as the reports name it.
fn pin_position(prj: &Project, symbols: &Symbols, pg: &Page, spec: &str) -> Result<PinAt, String> {
    let (dev, pin) = spec.rsplit_once(':').ok_or_else(|| tr_fmt!("{} is not a connection point (TAG:PIN)", spec))?;
    let id = dev.strip_prefix('#').and_then(|n| n.parse::<u64>().ok());
    let mut found: Vec<PinAt> = Vec::new();
    for s in &pg.symbols {
        let named = |f: Func| matches!(f, Func::Potential | Func::Interruption) && s.label == dev;
        let hit = match id {
            Some(id) => s.id == id,
            None => {
                let terminal = |f: Func| f == Func::Terminal && dev.split_once(':').is_some_and(|(tag, key)| tag == s.tag && key == prj.terminal_key(s));
                s.tag == dev || symbols.get(&s.sym).is_some_and(|d| named(s.func(&d)) || terminal(s.func(&d)))
            }
        };
        if hit {
            let pins = pins_of(symbols, s);
            for (label, q) in &pins {
                if *label == pin && !found.iter().any(|f| f.pos.same(*q)) {
                    found.push(PinAt { pos: *q, symbol: s.id, pins: pins.len() });
                }
            }
        }
    }
    match found.as_slice() {
        [q] => Ok(*q),
        [] => Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No connection point {} on this page", spec))),
        _ => Err(tr_fmt!("{} is ambiguous: use #id:pin", spec)),
    }
}

/// The two ends of a wire between connection points: not the same point and not both
/// ends of a function with two connection points (a coil, contact or lamp would be
/// short-circuited; bridges between poles of a multi-pole symbol stay possible).
fn wire_ends(prj: &Project, symbols: &Symbols, pg: &Page, from: &str, to: &str) -> Result<(P, P), String> {
    let (a, b) = (pin_position(prj, symbols, pg, from)?, pin_position(prj, symbols, pg, to)?);
    if a.pos.same(b.pos) {
        return Err(tr("Start and end are the same connection point").to_string());
    }
    if a.symbol == b.symbol && a.pins == 2 {
        return Err(tr_fmt!("{} and {} are both ends of one function: the wire would short-circuit it", from, to));
    }
    Ok((a.pos, b.pos))
}

/// Orthogonal path through the points: vertical first, then horizontal.
fn orthogonal(pts: &[P]) -> Vec<P> {
    let mut out = vec![pts[0]];
    for &q in &pts[1..] {
        let last = *out.last().unwrap();
        if last.x != q.x && last.y != q.y {
            out.push(p(last.x, q.y));
        }
        out.push(q);
    }
    out
}

/// The ids of `a` that exist on the page.
fn selection(pg: &Page, a: &Args) -> Result<BTreeSet<u64>, String> {
    let all: BTreeSet<u64> = ops::all_ids(pg).into_iter().collect();
    let sel: BTreeSet<u64> = a.ids("ids").into_iter().collect();
    match sel.difference(&all).next() {
        Some(id) => Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No item with id {}", id))),
        None => Ok(sel),
    }
}

fn list_symbols(prj: &Project, a: &Args) -> Result<Value, String> {
    let query = a.str("query").unwrap_or_default().to_lowercase();
    let category = a.str("category").map(|c| c.trim().to_ascii_lowercase());
    let function_texts: std::collections::HashMap<&str, &str> = prj.symbols.iter().map(|u| (u.key.as_str(), u.default_function_text.as_str())).collect();
    let defaults: std::collections::HashMap<_, _> = prj.symbols.iter().map(|u| (u.key.as_str(), &u.default_values)).collect();
    let user: Vec<SymbolRef> = prj.symbols.iter().filter_map(|u| prj.symbol(&u.key)).collect();
    // Each shipped key as the project's standards draw it.
    let list = symbols::library()
        .iter()
        .filter_map(|d| prj.symbol(d.key))
        .chain(user)
        .filter(|d| query.is_empty() || d.key.to_lowercase().contains(&query) || d.name.to_lowercase().contains(&query))
        .filter(|d| category.as_ref().is_none_or(|c| snake(d.category) == *c))
        .map(|d| {
            let pins: Vec<Value> = d.pins.iter().map(|pd| json!({ "pin": pd.label, "x": pd.pos.x, "y": pd.pos.y })).collect();
            json!({
                "key": d.key,
                "name": d.name,
                "category": snake(d.category),
                "function": func_name(d.func),
                "letter": d.letter,
                "letter_class": openecraft_core::letter_codes::symbol_class(prj, &d),
                "default_label": d.default_label,
                "default_function_text": function_texts.get(d.key).copied().unwrap_or_default(),
                "default_values": defaults.get(d.key),
                "plc_point": d.plc_point,
                "plc_channels": d.plc_channels,
                "property_blocks": d.prims.iter().filter_map(|p| if let symbols::Prim::PropertyBlock(block) = p { Some(block) } else { None }).collect::<Vec<_>>(),
                "part_pictures": d.prims.iter().filter_map(|p| match p {
                    symbols::Prim::PartPicture { source, corners, name, data } => Some(json!({ "source": source, "corners": corners, "fallback": (!data.is_empty()).then_some(name) })),
                    _ => None,
                }).collect::<Vec<_>>(),
                "pins": pins,
                "fluid_ports": d.fluid_ports,
                "pin_directions": d.pin_directions,
                "pin_label_sides": d.pin_label_sides,
                "directed_junction": d.directed_junction,
                "bridges": d.bridges,
            })
        });
    Ok(Value::Array(list.collect()))
}

/// The tag given to a function at `pos`, completed with the structure in effect there
/// like a tag typed in the editor (`-F2` on a page at `+MP` is `+MP-F2`); `None` when
/// it is missing or empty.
fn entered_tag(prj: &Project, page: usize, pos: P, a: &Args) -> Result<Option<String>, String> {
    let Some(tag) = a.str("tag").filter(|t| !t.trim().is_empty()) else { return Ok(None) };
    ops::check_tag_in(&prj.structures.notation, tag)?;
    Ok(Some(openecraft_core::structure::complete_at(&prj.pages[page], pos, tag.trim())))
}

pub(super) fn place_symbol(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let symbols = prj.symbol_table();
    let i = editable(prj, a.req("page"))?;
    let def = symbol_def(prj, a.req("symbol"))?;
    // A given tag decides the device the new function belongs to, like the last
    // placed main function in the editor.
    let mut ctx = PlaceCtx::default();
    let pos = on_page(prj, i, num(a, "x").unwrap_or_default(), num(a, "y").unwrap_or_default())?;
    // An empty tag means the next free one, as without the parameter.
    let tag = entered_tag(prj, i, pos, a)?;
    let tag = tag.as_deref();
    ctx.tag_given = tag.is_some();
    if let Some(tag) = tag {
        match def.func {
            Func::Aux(_) | Func::Overview | Func::Connection => {
                ctx.last_main.insert(def.letter.into(), tag.into());
            }
            Func::Terminal => ctx.last_strip = Some(tag.into()),
            Func::Plug(_) => ctx.last_plug = Some(tag.into()),
            Func::Plc => {
                ctx.last_plc.insert(def.key.into(), tag.into());
            }
            _ => {}
        }
    }
    let mut sym = ops::new_symbol(prj, i, &ctx, &def, pos, rotation(a)?.unwrap_or(0), a.flag("mirror"));
    if let Some(tag) = tag.filter(|_| def.func.has_tag()) {
        if def.func == Func::Connection && sym.tag != tag {
            sym.pins = vec![openecraft_core::device_boxes::next_designation(prj, tag)];
        }
        sym.set_tag(tag);
    }
    let terminal = def.func == Func::Terminal;
    apply_symbol_params(&mut sym, a)?;
    apply_function_params(&mut sym, a, terminal);
    let plc_tag = def.plc_channel.as_ref().map(|_| sym.tag.clone());
    let (id, tag) = (sym.id, sym.tag.clone());
    prj.pages[i].symbols.push(sym);
    // A new terminal with a level (7@2) takes nothing over from the number it was placed with.
    if let Some(key) = a.str("label").filter(|l| terminal && openecraft_core::strips::parse_key(l).1.is_some()) {
        if let Err(e) = panel::refitting(prj, &tag, |prj| openecraft_core::strips::set_key_of_new(prj, &tag, id, key)) {
            prj.pages[i].symbols.pop();
            return Err(e);
        }
    }
    let mut out = symbol_json(prj, &symbols, prj.pages[i].symbols.last().expect("placed"));
    let cut = routing::insert_into_wires(prj, i, &BTreeSet::from([id]));
    if cut > 0 {
        out["wires_cut"] = json!(cut);
    }
    if let Some(tag) = plc_tag {
        parts::link_unassigned_plc_parts(prj, &parts::PartsDb::new(Vec::new()), Some(&tag));
    }
    Ok(out)
}

/// The symbol the argument `id` names and its page, which may be edited.
fn placed(prj: &Project, a: &Args) -> Result<(usize, u64), String> {
    let id = placed_id(prj, a)?;
    let (page, ..) = placement_ops::drawn(prj, id)?;
    if !prj.pages[page].kind.is_drawing() {
        return Err(crate::coded(crate::ErrorKind::Locked, tr_fmt!("Page {} is generated and cannot be edited", prj.pages[page].name)));
    }
    Ok((page, id))
}

/// The symbol the argument `id` names, on whatever page.
fn placed_id(prj: &Project, a: &Args) -> Result<u64, String> {
    let id = a.int("id").unwrap_or_default() as u64;
    if openecraft_core::properties::find_symbol(prj, id).is_none() {
        if prj.layout.enclosures.iter().flat_map(|e| &e.items).any(|item| item.id == id) {
            return Err(tr_fmt!("Item {} is in the panel layout: change it with set_panel_item or place_panel_device", id));
        }
        return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No symbol with id {}", id)));
    }
    Ok(id)
}

/// The placement `id` as the answer of a command, with its page and its representation type.
fn placement_json(prj: &Project, id: u64) -> Result<Value, String> {
    let (page, s, _) = placement_ops::drawn(prj, id)?;
    let mut out = symbol_json(prj, &prj.symbol_table(), s);
    out["page"] = prj.pages[page].name.as_str().into();
    out["type"] = representation::placed_type(prj, page, s).key.into();
    Ok(out)
}

fn place_function(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let given = |name: &str| a.value(name).is_some_and(|v| !v.is_null());
    let item = a.int("id").and_then(|id| prj.layout.enclosures.iter().find_map(|e| e.item(id as u64)));
    let id = match item.and_then(|it| openecraft_core::placements::item_function(prj, it)) {
        Some(function) => function,
        None => placed_id(prj, a)?,
    };
    if a.str("enclosure").is_some() {
        if let Some(name) = ["page", "symbol", "rotation", "mirror"].into_iter().find(|name| given(name)) {
            return Err(tr_fmt!("Parameter {} does not go with {}", name, "enclosure"));
        }
        let (enclosure, face) = super::panel::device_place(prj, a)?;
        let at = p(a.num("x").unwrap_or_default(), a.num("y").unwrap_or_default());
        let item = placement_ops::place_in_panel(prj, id, enclosure, face, at)?;
        let e = &prj.layout.enclosures[enclosure];
        let it = e.item(item).ok_or_else(|| tr_fmt!("No enclosure {}", e.name))?;
        let mut out = super::panel::item_json(prj, it);
        out["enclosure"] = e.name.as_str().into();
        out["type"] = "panel_2d".into();
        out["function"] = openecraft_core::placements::item_function(prj, it).into();
        return Ok(out);
    }
    if given("face") {
        return Err(tr_fmt!("Parameter {} does not go with {}", "face", "page"));
    }
    if let Some(name) = ["page", "symbol"].into_iter().find(|name| a.str(name).is_none()) {
        return Err(tr_fmt!("Missing parameter: {}", name));
    }
    let page = editable(prj, a.req("page"))?;
    let def = symbol_def(prj, a.req("symbol"))?;
    let pos = on_page(prj, page, num(a, "x").unwrap_or_default(), num(a, "y").unwrap_or_default())?;
    let placed = placement_ops::place(prj, id, page, def.key, pos, rotation(a)?.unwrap_or(0), a.flag("mirror"))?;
    let mut out = placement_json(prj, placed.id)?;
    if placed.wires_cut > 0 {
        out["wires_cut"] = placed.wires_cut.into();
    }
    if let Some(from) = placed.moved_from {
        out["function_moved"] = json!({ "from": from, "to": placed.id });
    }
    Ok(out)
}

fn move_placement(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let (from, id) = placed(prj, a)?;
    let page = match a.str("page") {
        Some(name) => editable(prj, name)?,
        None => from,
    };
    let pos = on_page(prj, page, num(a, "x").unwrap_or_default(), num(a, "y").unwrap_or_default())?;
    let cut = placement_ops::move_to(prj, id, page, pos)?;
    let mut out = placement_json(prj, id)?;
    if cut > 0 {
        out["wires_cut"] = cut.into();
    }
    Ok(out)
}

fn remove_placement(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let id = a.int("id").unwrap_or_default() as u64;
    let device = |it: &PanelItem| it.kind == panel::ItemKind::Device && !it.tag.is_empty();
    if openecraft_core::properties::find_symbol(prj, id).is_none() && prj.layout.enclosures.iter().filter_map(|e| e.item(id)).any(device) {
        let (tag, function) = placement_ops::remove_item(prj, id)?;
        return Ok(json!({ "removed": id, "tag": tag, "function": function }));
    }
    let (page, id) = placed(prj, a)?;
    let tag = prj.pages[page].symbols.iter().find(|s| s.id == id).map(|s| s.tag.clone());
    let function = placement_ops::remove(prj, id)?;
    Ok(json!({ "removed": id, "tag": tag, "function": function }))
}

fn link_placement(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let id = placed_id(prj, a)?;
    let function = a.int("function").unwrap_or_default() as u64;
    openecraft_core::placements::link(prj, id, function)?;
    let (page, s, _) = placement_ops::drawn(prj, id)?;
    Ok(json!({ "id": id, "function": s.function, "type": representation::placed_type(prj, page, s).key }))
}

fn set_main_function(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let id = placed_id(prj, a)?;
    let (main, auxiliary) = placement_ops::set_main(prj, id)?;
    let (_, s, _) = placement_ops::drawn(prj, main)?;
    Ok(json!({ "tag": s.tag, "main": main, "auxiliary": auxiliary }))
}

fn replace_symbol(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let (_, id) = placed(prj, a)?;
    let def = symbol_def(prj, a.req("symbol"))?;
    placement_ops::replace_symbol(prj, id, def.key)?;
    placement_json(prj, id)
}

fn list_symbol_replacements(prj: &Project, a: &Args) -> Result<Value, String> {
    let i = page_index(prj, a.req("page"))?;
    let list: Vec<Value> = ops::replacements(prj, i, &a.ids("ids"))
        .into_iter()
        .filter_map(|r| prj.symbol(&r.key).map(|d| json!({ "key": r.key, "name": d.name, "category": snake(d.category), "pins": r.pins })))
        .collect();
    Ok(Value::Array(list))
}

fn copy_symbol_to_project(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let i = editable(prj, a.req("page"))?;
    let ids = a.ids("ids");
    let key = ops::copy_symbol_to_project(prj, i, &ids)?;
    Ok(json!({ "symbol": key, "ids": ids }))
}

fn copy_symbol_for_all(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let key = a.req("symbol");
    symbol_def(prj, key)?;
    let done = ops::copy_symbol_for_all(prj, key, a.str("name").unwrap_or_default(), &BTreeSet::new())?;
    Ok(json!({ "symbol": done.key, "drawn": done.drawn, "left_on_released_pages": done.locked }))
}

fn replace_symbol_for_all(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let key = a.req("symbol");
    symbol_def(prj, key)?;
    let new = symbol_def(prj, a.req("replacement"))?.key;
    let done = ops::replace_symbol_for_all(prj, key, new, &BTreeSet::new())?;
    Ok(json!({ "replaced": done.replaced, "left_on_released_pages": done.released, "left_on_generated_pages": done.generated }))
}

fn merge_symbol_definitions(prj:&mut Project,a:&Args)->Result<Value,String> {
    let items=a.value("definitions").and_then(|v|v.get("items")).filter(|v|v.is_array())
        .ok_or_else(||tr("Symbol definitions need an items array").to_string())?;
    let definitions:Vec<openecraft_core::symlib::UserSymbol>=serde_json::from_value(items.clone()).map_err(|e|e.to_string())?;
    if definitions.iter().any(|d|d.key.trim().is_empty()) {return Err(tr("A symbol definition needs a key").into());}
    let before=prj.symbols.len();let keys=ops::merge_symbol_definitions(prj,&definitions);
    Ok(json!({"keys":keys,"added":prj.symbols.len()-before}))
}

fn create_symbol_from_image(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let (file, data) = (a.req("file"), a.req("data"));
    // An SVG drawing as its text (perhaps after a byte order mark), else base64.
    let bytes = if data.trim_start_matches(|c: char| c == '\u{feff}' || c.is_whitespace()).starts_with('<') {
        data.as_bytes().to_vec()
    } else {
        openecraft_core::document::Document { name: file.into(), data: data.trim().to_string().into() }.bytes()?
    };
    let pins = openecraft_core::symbol_image::parse_pins(a.str("pins").unwrap_or_default())?;
    let mut u = openecraft_core::symbol_image::symbol(&prj.symbols, a.req("name"), file, &bytes, a.num("width").unwrap_or_default(), a.num("height"), pins)?;
    if let Some(library) = a.str("library").map(str::trim).filter(|l| !l.is_empty()) {
        u.library = library.into();
    }
    let out = json!({ "key": u.key, "pins": u.pins.iter().map(|pin| &pin.label).collect::<Vec<_>>(), "graphics": u.prims.len(), "problems": openecraft_core::symlib::problems(&u) });
    prj.symbols.push(u);
    Ok(out)
}

fn import_ema(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let variants = openecraft_core::symlib::ema::decode_with_library(a.req("xml"), &prj.symbols)?;
    let added = openecraft_core::symlib::ema::import_project(prj, &variants);
    let windows: Vec<_> = variants.iter().filter_map(openecraft_core::macros::eplan_window).collect();
    Ok(json!({"added":added,"variants":variants,"macros":windows}))
}

/// The definitions `user:eplan-lib:<library>:<number>:<variant>` of an EPLAN project export.
pub fn import_eplan_symbol_definitions(prj: &mut Project, a: &Args) -> Result<Value, String> {
    use openecraft_core::symlib::{self, ema::definitions};
    let wanted = match a.str("symbols").filter(|s| !s.trim().is_empty()) {
        Some(list) => definitions::wanted(list).map_err(|symbol| tr_fmt!("Not a symbol: {}", symbol))?,
        None => definitions::needed(prj, a.flag("refresh")),
    };
    if wanted.is_empty() {
        return Err(tr("The project has no unresolved EPLAN symbols: give the symbols to read, or refresh to read its definitions again").into());
    }
    let (read, not_found) = definitions::read(a.req("xml"), &wanted)?;
    let keys: Vec<String> = read.iter().map(|d| d.key.clone()).collect();
    let replaced: Vec<&String> = keys.iter().filter(|k| prj.symbols.iter().any(|s| &s.key == *k)).collect();
    let (added, _) = symlib::merge(&mut prj.symbols, symlib::SymbolLibrary { symbols: read });
    Ok(json!({ "added": added, "replaced": replaced, "keys": keys, "not_found": not_found }))
}

pub fn insert_macro(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let lib = MacroLibrary::from_json(a.req("macro"))?;
    let m = lib.pick(a.str("name"), a.str("variant").unwrap_or_default())?;
    let values: std::collections::BTreeMap<String, String> = match a.value("values") {
        Some(values)=>serde_json::from_value(values.clone()).map_err(|error|error.to_string())?,
        None=>std::collections::BTreeMap::new(),
    };
    openecraft_core::macros::import_properties(prj, &m, false);
    let definitions = m.clip.symbol_defs.len();
    if m.kind == MacroKind::Page {
        let after = page_index(prj, a.req("page"))?;
        let at = macros::insert_page(prj, after, &m, &values);
        return Ok(json!({ "page": prj.pages[at].name, "variant": m.main_variant(), "symbol_definitions": definitions }));
    }
    let page = editable(prj, a.req("page"))?;
    let ids = ops::paste(prj, page, &m.resolve(&values), p(a.num("x").unwrap_or_default(), a.num("y").unwrap_or_default()));
    let macro_box = macro_boxes::record(prj, page, &m, &values, &ids);
    let wires = macro_boxes::connect(prj, page, macro_box, &m, &ids, false);
    Ok(json!({ "ids": ids, "macro_box": macro_box, "variant": m.main_variant(), "symbol_definitions": definitions, "wires": wires }))
}

fn update_macro(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let lib = MacroLibrary::from_json(a.req("macro"))?;
    let name = lib.pick(a.str("name"), "")?.name;
    let done = macro_boxes::update_macro(prj, &lib, Some(&name));
    Ok(json!({ "macro": name, "updated": done.updated, "locked": done.locked, "pages": done.pages }))
}

fn make_macro(prj: &Project, a: &Args) -> Result<Value, String> {
    let i = page_index(prj, a.req("page"))?;
    let ids: BTreeSet<u64> = a.ids("ids").into_iter().collect();
    let name = a.req("name").trim();
    if name.is_empty() {
        return Err(tr("The macro needs a name").into());
    }
    let mut m = macros::capture(prj, i, (!ids.is_empty()).then_some(&ids), name)?;
    m.category = a.str("category").unwrap_or_default().trim().to_string();
    if let Some(d) = a.str("description") {
        m.description = d.to_string();
    }
    Ok(json!({ "macro": m, "kind": if m.kind == MacroKind::Page { "page" } else { "window" }, "placeholders": m.placeholders() }))
}

fn place_part(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let number = a.req("part").trim().to_string();
    let db = parts::PartsDb::default();
    let part = parts::find_part(prj, None, &number).map(std::borrow::Cow::into_owned);
    let part = part.ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown part: {}", number)))?;
    let i = editable(prj, a.req("page"))?;
    let pos = on_page(prj, i, num(a, "x").unwrap_or_default(), num(a, "y").unwrap_or_default())?;
    let key = a.str("variant");
    let rot = rotation(a)?.unwrap_or(0);
    let tag = entered_tag(prj, i, pos, a)?;
    let tag = tag.as_deref();
    let selected = part.eplan_variants.iter().find(|v| match key {
        Some(key) => v["symbol"]["key"].as_str() == Some(key),
        None => v["function_type"].as_u64() == Some(1),
    });
    if let Some((variant, mut m)) = selected.and_then(|v| openecraft_core::macros::eplan_window_of(v.as_ref())) {
        if tag.is_some() {
            return Err(tr("A multi-device window carries its own device tags").into());
        }
        m.clip.transform(rot, a.flag("mirror"));
        openecraft_core::symlib::ema::install(&mut prj.symbols, &[variant]);
        let values = Default::default();
        let ids = ops::paste(prj, i, &m.resolve(&values), pos);
        let macro_box = macro_boxes::record(prj, i, &m, &values, &ids);
        let wires = macro_boxes::connect(prj, i, macro_box, &m, &ids, false);
        return Ok(json!({"part":number,"ids":ids,"macro":m.name,"wires":wires}));
    }
    let choice = openecraft_core::symlib::ema::part_symbol_for_card(prj, &part, key, tag);
    let (symbol, pins) = match (choice, key) {
        (Some(found), _) => found,
        (None, None) => openecraft_core::unplaced::part_symbol(&part).ok_or_else(|| tr_fmt!("Part {} has no function with a symbol", number))?,
        (None, Some(key)) => variant_symbol(prj, &part, key)?,
    };
    let def = symbol_def(prj, symbol)?;
    if let (Some(tag), Some(c)) = (tag, &def.plc_channel) {
        if prj.channel_placed(tag, &c.family, c.input, c.index) {
            return Err(tr_fmt!("{} is already placed on PLC card {}", c.designation, tag));
        }
    }
    let mut ctx = PlaceCtx { plc_article: Some(number.clone()), ..Default::default() };
    if let Some(tag) = tag {
        ctx.last_plc.insert(def.key.into(), tag.into());
    }
    let mut sym = ops::new_symbol(prj, i, &ctx, &def, pos, rot, a.flag("mirror"));
    if let Some(tag) = tag {
        sym.set_tag(tag);
    }
    if pins.len() == sym.pins.len() {
        sym.pins = pins;
    }
    let id = sym.id;
    let mut out = symbol_json(prj, &prj.symbol_table(), &sym);
    out["part"] = json!(number);
    prj.pages[i].symbols.push(sym);
    parts::assign_placed_function_part(prj, &db, i, id, &number);
    let cut = routing::insert_into_wires(prj, i, &BTreeSet::from([id]));
    if cut > 0 {
        out["wires_cut"] = json!(cut);
    }
    Ok(out)
}

/// A symbol of the project that is no EPLAN variant of the part, placed for it.
fn variant_symbol(prj: &Project, part: &parts::Part, key: &str) -> Result<(&'static str, Vec<String>), String> {
    use openecraft_core::unplaced::{part_symbol_as, Mismatch};
    part_symbol_as(prj, part, key).map_err(|mismatch| match mismatch {
        Mismatch::Unknown => tr_fmt!("{} is no EPLAN variant of part {} and no symbol of the project", key, part.number),
        Mismatch::Pins(pins) => {
            let functions: Vec<String> = part.functions.iter().map(|f| f.pin_list().join(" ")).filter(|p| !p.is_empty()).collect();
            tr_fmt!("The connection points of symbol {} ({}) are not those of a function of part {} ({})", key, pins.join(" "), part.number, functions.join(" / "))
        }
    })
}

fn update_symbol(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let symbols = prj.symbol_table();
    let i = editable(prj, a.req("page"))?;
    let id = a.int("id").unwrap_or_default() as u64;
    let old = prj.pages[i].symbols.iter().find(|x| x.id == id).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No symbol with id {}", id)))?.pos;
    let to = on_page(prj, i, num(a, "x").unwrap_or(old.x.into()), num(a, "y").unwrap_or(old.y.into()))?;
    // A tag typed like in the editor: the structure in effect where the symbol ends up completes it.
    let tag = match a.str("tag") {
        Some(t) => {
            ops::check_tag_in(&prj.structures.notation, t)?;
            Some(openecraft_core::structure::complete_at(&prj.pages[i], to, t.trim()))
        }
        None => None,
    };
    let rot = rotation(a)?;
    // The label and the text of a further placement are those of its function.
    let placement = prj.pages[i].symbols.iter().any(|x| x.id == id && x.is_placement());
    let function = match placement && (a.str("label").is_some() || a.str("function_text").is_some()) {
        true => Some(prj.editable_function(id)?),
        false => None,
    };
    let dropped = match a.str("symbol") {
        Some(key) => ops::replace_symbol(prj, i, id, key)?,
        None => Vec::new(),
    };
    // A terminal whose key is refused is left as it was; one with a level of its own moves
    // to another strip only where its level is free there.
    let at = prj.pages[i].symbols.iter().position(|x| x.id == id).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No symbol with id {}", id)))?;
    let terminal = !placement && symbols.get(&prj.pages[i].symbols[at].sym).is_some_and(|d| d.func == Func::Terminal);
    if let (true, Some(tag)) = (terminal, &tag) {
        openecraft_core::strips::check_strip_change(prj, i, at, tag)?;
    }
    let own = prj.pages[i].symbols[at].own_level();
    let keyed = a.str("label").is_some_and(|l| openecraft_core::strips::parse_key(l).1.is_some() || own.is_some());
    let backup = (terminal && keyed).then(|| prj.clone());
    // Scaled before it moves: a symbol that cannot be scaled is left as it is.
    if let Some(factor) = num_in(a, "scale", openecraft_core::symlib::SCALE_RANGE.0, openecraft_core::symlib::SCALE_RANGE.1)? {
        ops::set_symbol_scale(prj, i, id, factor)?;
    }
    if !to.same(old) {
        routing::move_selection(prj, i, &BTreeSet::from([id]), to - old);
    }
    // Turned and mirrored with its wires.
    let s = prj.pages[i].symbols.iter().find(|x| x.id == id).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No symbol with id {}", id)))?;
    let mirror = a.value("mirror").and_then(Value::as_bool).unwrap_or(s.mirror);
    routing::orient(prj, i, id, rot.unwrap_or(s.rot), mirror);
    let symbols = if a.value("scale").is_some() { prj.symbol_table() } else { symbols };
    // The function moves to the device of the tag with what is set on it (issue #1132).
    if let Some(tag) = tag {
        placement_ops::retag(prj, id, &tag)?;
    }
    let sym = prj.pages[i].symbols.iter_mut().find(|x| x.id == id).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No symbol with id {}", id)))?;
    apply_symbol_params(sym, a)?;
    if !placement {
        apply_function_params(sym, a, terminal);
    } else if let Some(function) = function {
        let (page, at) = prj.pages.iter().enumerate().find_map(|(page, p)| p.symbols.iter().position(|x| x.id == function).map(|at| (page, at))).expect("the function is on a page");
        let terminal = symbols.get(&prj.pages[page].symbols[at].sym).is_some_and(|d| d.func == Func::Terminal);
        apply_function_params(&mut prj.pages[page].symbols[at], a, terminal);
        if terminal {
            terminal_label(prj, page, function, a)?;
        }
    }
    if terminal {
        if let Err(e) = terminal_label(prj, i, id, a) {
            if let Some(b) = backup {
                *prj = b;
            }
            return Err(e);
        }
    }
    let sym = prj.pages[i].symbols.iter().find(|x| x.id == id).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No symbol with id {}", id)))?;
    let mut answer = symbol_json(prj, &symbols, sym);
    if let (false, Some(fields)) = (dropped.is_empty(), answer.as_object_mut()) {
        fields.insert("dropped_points".into(), json!(dropped.iter().map(|(id, designation)| json!({ "id": id, "designation": designation })).collect::<Vec<_>>()));
    }
    Ok(answer)
}

fn place_pin_label(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let symbols = prj.symbol_table();
    let i = editable(prj, a.req("page"))?;
    let id = a.int("id").unwrap_or_default() as u64;
    let si = prj.pages[i].symbols.iter().position(|x| x.id == id).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No symbol with id {}", id)))?;
    let s = &prj.pages[i].symbols[si];
    let def = symbols.get(&s.sym).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown symbol: {}", s.sym)))?;
    let pin = a.req("pin");
    let pi = pins_of(&symbols, s).iter().position(|(label, _)| label == pin).ok_or_else(|| tr_fmt!("Symbol {} has no connection point {}", id, pin))?;
    let side = match a.str("side").unwrap_or("auto") {
        "auto" => None,
        name => Some(LabelSide::from_name(name).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown side: {}", name)))?),
    };
    let shift = p(num_in(a, "dx", -50.0, 50.0)?.unwrap_or(0.0), num_in(a, "dy", -50.0, 50.0)?.unwrap_or(0.0));
    // The poles of a single-line symbol on one point share the place of the first.
    let pi = openecraft_core::render::stack_head(&def, &prj.pages[i].symbols[si], pi);
    let s = &mut prj.pages[i].symbols[si];
    let label = PinPlacement { side: side.map(|x| x.in_symbol(s.rot, s.mirror)), offset: shift.untransform(s.rot, s.mirror) };
    s.set_pin_placement(pi, label);
    if pi == 0 {
        s.pin_label = None;
    }
    let s = &prj.pages[i].symbols[si];
    let place = openecraft_core::render::pin_label_places(prj, &openecraft_core::index::Index::build(prj), i, &def, s).into_iter().find(|l| l.pin == pi);
    Ok(json!({
        "id": id,
        "pin": pin,
        "auto": label.is_auto(),
        "side": place.as_ref().map(|l| l.side.on_page(s.rot, s.mirror).name()),
        "x": place.as_ref().map(|l| l.pos.x),
        "y": place.as_ref().map(|l| l.pos.y),
    }))
}

/// The function (page and index) whose connection points symbol `id` of page `page` shows.
fn point_owner(prj: &Project, page: usize, id: u64) -> Result<(usize, usize), String> {
    let s = prj.pages[page].symbols.iter().find(|x| x.id == id).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No symbol with id {}", id)))?;
    let function = prj.function_of(s).id;
    prj.pages.iter().enumerate().find_map(|(page, p)| p.symbols.iter().position(|x| x.id == function).map(|i| (page, i))).ok_or_else(|| tr_fmt!("No symbol with id {}", function))
}

/// The pin of connection point `point` (a designation or `#id`) of symbol `s`.
fn point_pin(def: &symbols::SymbolDef, s: &SymbolInst, point: &str) -> Result<usize, String> {
    let by_id = point.strip_prefix('#').and_then(|n| n.parse::<u32>().ok()).and_then(|n| s.pin_of_point(n));
    (0..def.pins.len())
        .find(|&pin| s.point_value(def, pin, "designation").as_deref() == Some(point))
        .or(by_id.filter(|&pin| pin < def.pins.len()))
        .ok_or_else(|| tr_fmt!("Symbol {} has no connection point {}", s.id, point))
}

fn list_points(prj: &Project, a: &Args) -> Result<Value, String> {
    let page = page_index(prj, a.req("page"))?;
    let (fp, fi) = point_owner(prj, page, a.int("id").unwrap_or_default() as u64)?;
    let s = &prj.pages[fp].symbols[fi];
    let def = prj.symbol(&s.sym).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown symbol: {}", s.sym)))?;
    let points: Vec<Value> = (0..def.pins.len())
        .map(|pin| {
            let mut point = serde_json::Map::new();
            point.insert("id".into(), json!(s.point_id(pin)));
            point.insert("pin".into(), json!(pin + 1));
            for (name, _) in openecraft_core::points::ATTRIBUTES {
                point.insert((*name).into(), json!(s.point_value(&def, pin, name).unwrap_or_default()));
            }
            let set: Vec<&String> = s.point_values.get(&s.point_id(pin)).into_iter().flat_map(|v| v.keys()).collect();
            point.insert("set".into(), json!(set));
            Value::Object(point)
        })
        .collect();
    Ok(json!({ "function": s.id, "points": points }))
}

/// Sets attribute `attribute` of a connection point to `value`; empty drops the value set there.
fn set_point_property(prj: &mut Project, a: &Args, value: &str) -> Result<Value, String> {
    let page = editable(prj, a.req("page"))?;
    let id = a.int("id").unwrap_or_default() as u64;
    prj.editable_function(id)?;
    let (fp, fi) = point_owner(prj, page, id)?;
    let def = prj.symbol(&prj.pages[fp].symbols[fi].sym).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown symbol: {}", prj.pages[fp].symbols[fi].sym)))?;
    let s = &mut prj.pages[fp].symbols[fi];
    let pin = point_pin(&def, s, a.req("point"))?;
    let attribute = a.req("attribute");
    s.set_point_value(pin, attribute, value)?;
    Ok(json!({ "function": s.id, "id": s.point_id(pin), "attribute": attribute, "value": s.point_value(&def, pin, attribute) }))
}

fn place_contact_image(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let symbols = prj.symbol_table();
    let i = editable(prj, a.req("page"))?;
    let id = a.int("id").unwrap_or_default() as u64;
    let si = prj.pages[i].symbols.iter().position(|x| x.id == id).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No symbol with id {}", id)))?;
    let def = symbols.get(&prj.pages[i].symbols[si].sym).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown symbol: {}", prj.pages[i].symbols[si].sym)))?;
    let image = |prj: &Project| render::contact_image(prj, &openecraft_core::index::Index::build(prj), i, &def, &prj.pages[i].symbols[si]);
    let now = image(prj).ok_or_else(|| tr_fmt!("Symbol {} draws no contact image", id))?;
    let place = match a.str("place").map(str::trim) {
        None => None,
        Some("auto") => Some(None),
        Some(code) => Some(Some(ContactImagePlace::from_code(code).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown setting: {}", code)))?)),
    };
    let (x, y) = (num_in(a, "x", -500.0, 500.0)?, num_in(a, "y", -500.0, 500.0)?);
    let s = &mut prj.pages[i].symbols[si];
    if let Some(place) = place {
        s.contact_image_place = place;
    }
    let at = now.origin - s.pos;
    s.contact_image_offset = (x.is_some() || y.is_some()).then(|| p(x.unwrap_or(at.x), y.unwrap_or(at.y)));
    let s = &prj.pages[i].symbols[si];
    let (place, by_hand) = (s.contact_image_place.map_or("auto", ContactImagePlace::code), s.contact_image_offset.is_some());
    let image = image(prj).ok_or_else(|| tr_fmt!("Symbol {} draws no contact image", id))?;
    Ok(json!({ "id": id, "place": place, "by_hand": by_hand, "x": image.origin.x, "y": image.origin.y, "rows": image.rows.len() }))
}

fn set_pin_connection_directions(prj:&mut Project,a:&Args)->Result<Value,String> {
    let key=a.req("symbol");
    let pin=int_in(a,"pin",0,u32::MAX.into())?.unwrap_or(0) as usize;
    let mut mask=0;
    for direction in a.req("directions").split(',').map(str::trim) {
        mask|=match direction {"up"=>1,"right"=>2,"down"=>4,"left"=>8,"all"=>15,"none"=>0,_=>return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown connection direction: {}",direction)))};
    }
    let symbol=prj.symbols.iter_mut().find(|s|s.key==key).ok_or_else(||crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown user symbol: {}",key)))?;
    if pin>=symbol.pins.len() {return Err(tr_fmt!("Connection point index {} is out of range",pin));}
    if mask==15 {symbol.pin_directions.remove(&pin);} else {symbol.pin_directions.insert(pin,mask);}
    Ok(json!({"symbol":key,"pin":pin,"directions":mask}))
}

fn set_pin_designation_side(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let key = a.req("symbol");
    let pin = int_in(a, "pin", 0, u32::MAX.into())?.unwrap_or(0) as usize;
    let side = match a.req("side").trim() {
        "auto" => None,
        name => Some(LabelSide::from_name(name).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown side: {}", name)))?),
    };
    let symbol = prj.symbols.iter_mut().find(|s| s.key == key).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown user symbol: {}", key)))?;
    if pin >= symbol.pins.len() {
        return Err(tr_fmt!("Connection point index {} is out of range", pin));
    }
    match side {
        Some(side) => symbol.pin_label_sides.insert(pin, side),
        None => symbol.pin_label_sides.remove(&pin),
    };
    Ok(json!({ "symbol": key, "pin": pin, "side": side.map_or("auto", LabelSide::name) }))
}

fn set_symbol_junction_paths(prj:&mut Project,a:&Args)->Result<Value,String> {
    let key=a.req("symbol");
    let value=a.value("paths").expect("required object");
    for name in value.as_object().expect("checked object").keys() {
        if !["links","directed"].contains(&name.as_str()) {return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown parameter: {}",name)));}
    }
    let invalid=||tr("Junction paths need distinct valid connection point indexes").to_string();
    let links:Vec<(usize,usize)>=serde_json::from_value(value["links"].clone()).map_err(|_|invalid())?;
    let directed=match value.get("directed") {Some(v)=>v.as_bool().ok_or_else(invalid)?,None=>true};
    let symbol=prj.symbols.iter_mut().find(|s|s.key==key).ok_or_else(||crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown user symbol: {}",key)))?;
    if symbol.func!=Func::Junction {return Err(tr_fmt!("Symbol {} is not a junction",key));}
    if links.iter().any(|&(a,b)| a==b || a>=symbol.pins.len() || b>=symbol.pins.len()) {return Err(invalid());}
    symbol.bridges=links;
    symbol.directed_junction=directed;
    Ok(json!({"symbol":key,"directed":directed,"links":symbol.bridges}))
}

fn add_wire(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let i = editable(prj, a.req("page"))?;
    let pts = raw_points(a, "points").into_iter().map(|[x, y]| on_page(prj, i, x, y)).collect::<Result<Vec<P>, String>>()?;
    if pts.len() < 2 {
        return Err(tr("A wire needs at least two points").to_string());
    }
    let ids = push_path(prj, i, &pts,wire_policy(a.str("junction_policy").unwrap_or("inherit"))?);
    if ids.is_empty() {
        return Err(tr("The wire has no length").to_string());
    }
    Ok(json!({ "ids": ids }))
}

fn connect(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let symbols = prj.symbol_table();
    let i = editable(prj, a.req("page"))?;
    let (from, to) = wire_ends(prj, &symbols, &prj.pages[i], a.req("from"), a.req("to"))?;
    let mut pts = vec![from];
    for [x, y] in raw_points(a, "via") {
        pts.push(on_page(prj, i, x, y)?);
    }
    pts.push(to);
    let path = orthogonal(&pts);
    let ids = push_path(prj, i, &path,wire_policy(a.str("junction_policy").unwrap_or("inherit"))?);
    Ok(json!({ "ids": ids, "points": path.into_iter().map(xy).collect::<Vec<_>>() }))
}

/// The number of the connection of the wire `id` on the page `page`: that of the points on the
/// wire itself when they agree, else of the connection (the netlist is built only then).
fn wire_number(prj: &Project, page: usize, id: u64) -> String {
    let points = conndef::definition_points_of(&conndef::Index::new(prj, [page]), &[(page, id)]);
    let own = conndef::values_of(&points).number.text;
    let agree = points.iter().all(|c| c.number.is_empty() || c.number == own);
    if (!own.is_empty() && agree) || !prj.pages.iter().flat_map(|pg| &pg.conn_defs).any(|c| !c.number.is_empty()) {
        return own;
    }
    let open = openecraft_core::netlist::Netlist::build(prj, false);
    openecraft_core::wirenum::unit_of_wire(prj, &open, id).map(|unit| openecraft_core::wirenum::number_of(prj, &unit)).unwrap_or_default()
}

fn update_wire(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let i = editable(prj, a.req("page"))?;
    let policy=a.str("junction_policy").map(wire_policy).transpose()?;
    let id = a.int("id").unwrap_or_default() as u64;
    let class = class_arg(prj, a)?;
    let bend = if let Some(value) = a.value("bezier_offsets").filter(|v| !v.is_null()) {
        let offsets: Vec<[f32; 2]> = serde_json::from_value(value.clone()).map_err(|_| tr("Invalid Bézier offsets").to_string())?;
        Some(match offsets.as_slice() {
            [] => None,
            [a,b] if a.iter().chain(b).all(|v| v.is_finite()) => Some([p(a[0], a[1]), p(b[0], b[1])]),
            _ => return Err(tr("Invalid Bézier offsets").into()),
        })
    } else { None };
    let color = a.str("color").map(|v| wire_color(prj, v)).transpose()?;
    let cross = a.str("cross_section").map(cross_section).transpose()?;
    // The number of the connection is on its definition points (a point is placed for it
    // where there is none); those on a released page stay as they are, and none is placed there.
    let number = match a.str("number") {
        Some(n) => {
            let open = openecraft_core::netlist::Netlist::build(prj, false);
            if let Some(unit) = openecraft_core::wirenum::unit_of_wire(prj, &open, id) {
                let placed = conndef::placing_page(prj, &unit.wires, n).map(|pi| prj.pages[pi].id);
                let mut locked: Vec<u64> = unit.wires.iter().map(|&(pi, line)| (&prj.pages[pi], line)).filter(|(pg, line)| pg.locked && pg.conn_defs.iter().any(|c| c.line == *line && !c.number.is_empty())).map(|(pg, _)| pg.id).collect();
                locked.extend(placed.filter(|&pid| prj.pages.iter().any(|pg| pg.id == pid && pg.locked)));
                if !locked.is_empty() {
                    return Err(openecraft_core::model::released::Refusal::of(prj, locked).refuse());
                }
                conndef::set_number(prj, &unit.wires, n, !n.is_empty());
            }
            n.to_string()
        }
        None => wire_number(prj, i, id),
    };
    let w = prj.pages[i].wires.iter_mut().find(|w| w.id == id).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No wire with id {}", id)))?;
    if let Some(bend) = bend { w.bend = bend; }
    if let Some(policy)=policy {w.explicit_junctions=policy;}
    if let Some(hide) = a.value("hide_labels").and_then(Value::as_bool) {
        w.hide_labels = hide;
    }
    if let Some(layout) = a.value("labels") {
        let labels: Vec<openecraft_core::model::wiring::WireLabel> = layout.get("items").cloned()
            .and_then(|items| serde_json::from_value(items).ok()).ok_or_else(|| tr("Invalid wire label layout").to_string())?;
        // A kind this version does not know loads from a file as `Unknown`; a command refuses it.
        if labels.iter().any(|label| !label.is_valid() || label.kind == openecraft_core::model::wiring::WireLabelKind::Unknown) {return Err(tr("Invalid wire label layout").into());}
        w.labels = labels;
    }
    if let Some(v) = a.str("cable") {
        w.set_cable(v);
    }
    for (name, field) in [("core", &mut w.core), ("wire_type", &mut w.wire_type)] {
        if let Some(v) = a.str(name) {
            *field = v.into();
        }
    }
    for (name, field) in [("core_offset", &mut w.core_offset), ("cable_offset", &mut w.cable_offset)] {
        if a.value(name).is_some_and(|v| !v.is_null()) {
            *field = raw_points(a, name).first().map(|&[x, y]| p(x as f32, y as f32));
        }
    }
    if let Some(c) = color {
        w.color = c;
    }
    if let Some(c) = cross {
        w.cross_section = c;
    }
    if let Some(c) = class {
        w.class = c;
    }
    if let Some(m) = a.str("medium") {
        w.medium = if m.trim().is_empty() { None } else { Some(Medium::from_code(m).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown medium: {}", m)))?) };
    }
    if let Some(l) = a.num("length") {
        if !(l >= 0.0 && l.is_finite()) {
            return Err(crate::coded(crate::ErrorKind::OutOfRange, tr("The length must not be negative").to_string()));
        }
        w.length = l;
    }
    let medium = w.medium.map(|m| m.code()).unwrap_or_default();
    Ok(json!({ "id": w.id, "number": number, "hide_labels": w.hide_labels,"labels":w.labels,"junction_policy":w.junction_policy(), "color": w.color, "cross_section": w.cross_section, "wire_type": w.wire_type, "class": w.class, "cable": w.cable, "core": w.core, "bezier_offsets": w.bend.map(|b| b.map(xy)), "core_offset": w.core_offset.map(xy), "cable_offset": w.cable_offset.map(xy), "medium": medium, "length": w.length }))
}

/// Takes the style parameters of `add_text` / `update_text` that are given.
fn text_style_args(t: &mut TextItem, a: &Args) -> Result<(), String> {
    if let Some(s) = a.num("size") {
        if !(s >= 0.5 && s.is_finite()) {
            return Err(crate::coded(crate::ErrorKind::OutOfRange, tr("The text height must be at least 0.5 mm").to_string()));
        }
        t.size = s;
    }
    if let Some(v) = a.num("angle") {
        t.angle = v.rem_euclid(360.0);
    }
    if let Some(v) = a.str("align") {
        t.align = match v.trim().to_ascii_lowercase().as_str() {
            "left" => Anchor::Left,
            "center" | "centre" => Anchor::Center,
            "right" => Anchor::Right,
            _ => return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown alignment: {}", v))),
        };
    }
    if let Some(v) = a.str("valign") {
        t.valign = match v.trim().to_ascii_lowercase().as_str() {
            "top" => VAnchor::Top,
            "middle" => VAnchor::Middle,
            "bottom" => VAnchor::Bottom,
            _ => return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown vertical anchor: {}", v))),
        };
    }
    if let Some(w) = a.num("width") {
        if !(w >= 0.0 && w.is_finite()) {
            return Err(crate::coded(crate::ErrorKind::OutOfRange, tr("The wrap width must not be negative").to_string()));
        }
        t.width = w;
    }
    if let Some(f) = a.num("width_factor") {
        if !openecraft_core::model::WIDTH_FACTOR.contains(&f) {
            return Err(tr("The width factor must be from 0.1 to 10").to_string());
        }
        t.width_factor = f;
    }
    for (name, field) in [
        ("bold", &mut t.bold),
        ("italic", &mut t.italic),
        ("underline", &mut t.underline),
        ("frame", &mut t.frame),
        ("background", &mut t.background),
        ("path_function", &mut t.path_function),
    ] {
        if let Some(v) = a.value(name).and_then(Value::as_bool) {
            *field = v;
        }
    }
    if let Some(l) = a.str("link") {
        t.link = l.trim().to_string();
    }
    Ok(())
}

fn anchor_code(a: Anchor) -> &'static str {
    match a {
        Anchor::Left => "left",
        Anchor::Center => "center",
        Anchor::Right => "right",
    }
}

fn text_json(t: &TextItem) -> Value {
    let align = anchor_code(t.align);
    let valign = match t.valign {
        VAnchor::Top => "top",
        VAnchor::Middle => "middle",
        VAnchor::Bottom => "bottom",
    };
    json!({
        "id": t.id, "x": t.pos.x, "y": t.pos.y, "text": t.text, "size": t.size, "angle": t.angle, "align": align, "valign": valign,
        "width": t.width, "width_factor": t.factor(), "bold": t.bold, "italic": t.italic, "underline": t.underline, "frame": t.frame, "background": t.background,
        "link": t.link, "path_function": t.path_function
    })
}

fn add_text(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let i = editable(prj, a.req("page"))?;
    let pos = on_page(prj, i, num(a, "x").unwrap_or_default(), num(a, "y").unwrap_or_default())?;
    let id = prj.new_id();
    let layer = openecraft_core::graphics::new_item_layer(prj, "", openecraft_core::graphics::GraphicKind::Text);
    let mut t = TextItem { id, pos, text: a.req("text").into(), size: 3.5, layer, ..Default::default() };
    text_style_args(&mut t, a)?;
    let out = text_json(&t);
    prj.pages[i].texts.push(t);
    Ok(out)
}

/// The names of the layers in their order, those only items use after the defined ones.
fn layers_json(prj: &Project) -> Value {
    json!({ "layers": graphics::layer_names(prj) })
}

fn update_text(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let i = editable(prj, a.req("page"))?;
    let id = a.int("id").unwrap_or_default() as u64;
    let old = prj.pages[i].texts.iter().find(|t| t.id == id).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No text with id {}", id)))?.pos;
    let pos = match (num(a, "x"), num(a, "y")) {
        (None, None) => old,
        (x, y) => on_page(prj, i, x.unwrap_or(old.x.into()), y.unwrap_or(old.y.into()))?,
    };
    let t = prj.pages[i].texts.iter_mut().find(|t| t.id == id).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No text with id {}", id)))?;
    if let Some(s) = a.str("text") {
        t.text = s.into();
    }
    t.pos = pos;
    text_style_args(t, a)?;
    Ok(text_json(t))
}

fn set_shape_arrows(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let i = editable(prj, a.req("page"))?;
    let id = a.int("id").unwrap_or_default() as u64;
    let end = |key: &str| -> Result<Option<LineEnd>, String> {
        let Some(v) = a.str(key) else { return Ok(None) };
        let v = v.trim().to_ascii_lowercase();
        LineEnd::KNOWN.into_iter().find(|e| e.name() == v).map(Some).ok_or_else(|| tr_fmt!("Unknown arrow: {} (none, open, closed or filled)", v))
    };
    let (start, end) = (end("start")?, end("end")?);
    let s = prj.pages[i].graphics_mut().shapes_mut().iter_mut().find(|s| s.id == id).ok_or_else(|| tr_fmt!("No shape with id {}", id))?;
    if !graphics::takes_arrows(s) {
        return Err(tr("Only lines, arcs, polylines and open splines take arrows").to_string());
    }
    if let Some(e) = start {
        s.start_arrow = e;
    }
    if let Some(e) = end {
        s.end_arrow = e;
    }
    Ok(json!({ "id": s.id, "start": s.start_arrow.name(), "end": s.end_arrow.name() }))
}

fn line_type_json(t: &graphics::LineTypeDef, builtin: bool) -> Value {
    json!({
        "name": t.name,
        "builtin": builtin,
        "pattern": graphics::pattern_text(&t.pattern),
        "length": t.drawn_length(0.0),
        "color_index": t.color_index,
        "projection": t.projection.name(),
        "solid": t.is_solid(),
    })
}

fn line_types_json(prj: &Project) -> Value {
    let builtin = graphics::builtin_line_types().iter().map(|t| line_type_json(t, true));
    let own = prj.line_types.iter().filter(|t| !graphics::is_builtin_line_type(&t.name)).map(|t| line_type_json(t, false));
    json!({ "line_types": builtin.chain(own).collect::<Vec<_>>() })
}

fn known_line_type(prj: &Project, name: &str) -> Result<(), String> {
    match graphics::find_line_type(&prj.line_types, name) {
        Some(_) => Ok(()),
        None => Err(tr_fmt!("No line type {}", name)),
    }
}

fn set_line_type(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let name = a.req("name").trim();
    let mut def = prj.line_types.iter().find(|t| t.name == name).cloned().unwrap_or_else(|| graphics::LineTypeDef { name: name.into(), ..Default::default() });
    if let Some(p) = a.str("pattern") {
        def.pattern = graphics::parse_pattern(p).ok_or_else(|| tr_fmt!("Not a pattern: {}", p))?;
    }
    if let Some(l) = a.num("length") {
        def.length = l;
    }
    if let Some(c) = a.int("color_index") {
        def.color_index = u8::try_from(c).map_err(|_| tr_fmt!("Colour index {} is not from 0 to 255", c))?;
    }
    if let Some(p) = a.str("projection") {
        let p = p.trim().to_ascii_lowercase();
        def.projection = graphics::Projection::ALL.into_iter().find(|x| x.name() == p).ok_or_else(|| tr_fmt!("Unknown projection: {} (segment or continuous)", p))?;
    }
    graphics::define_line_type(prj, def)?;
    let t = prj.line_types.iter().find(|t| t.name == name).ok_or_else(|| tr_fmt!("No line type {}", name))?;
    Ok(line_type_json(t, false))
}

fn set_layer_line_type(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let (layer, name) = (a.req("layer"), a.req("line_type").trim());
    known_line_type(prj, name)?;
    if !prj.layers.iter().any(|l| l.name == layer) {
        if !graphics::layer_names(prj).iter().any(|l| l == layer) {
            return Err(tr_fmt!("No layer {}", layer));
        }
        prj.layers.push(graphics::Layer::new(layer));
    }
    let table = prj.line_types.clone();
    let l = prj.layers.iter_mut().find(|l| l.name == layer).ok_or_else(|| tr_fmt!("No layer {}", layer))?;
    l.set_line_type(name, &table);
    Ok(json!({ "layer": l.name, "line_type": l.line_type_key() }))
}

fn set_shape_line_type(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let i = editable(prj, a.req("page"))?;
    let id = a.int("id").unwrap_or_default() as u64;
    let name = a.str("line_type").map(str::trim);
    if let Some(n) = name.filter(|n| !n.is_empty()) {
        known_line_type(prj, n)?;
    }
    let length = match a.num("pattern_length") {
        Some(l) if !(0.0..=graphics::MAX_PATTERN).contains(&l) => return Err(tr("The pattern length must be from 0 to 1000 mm").to_string()),
        l => l,
    };
    let table = prj.line_types.clone();
    let s = prj.pages[i].graphics_mut().shapes_mut().iter_mut().find(|s| s.id == id).ok_or_else(|| tr_fmt!("No shape with id {}", id))?;
    if let Some(n) = name {
        graphics::set_shape_line_type(s, n, &table);
    }
    if let Some(l) = length {
        s.pattern_length = l;
    }
    Ok(json!({ "id": s.id, "line_type": graphics::shape_line_type_key(s), "pattern_length": s.pattern_length }))
}
fn shape_of<'a>(page: &'a Page, a: &Args) -> Result<&'a Shape, String> {
    let id = a.int("id").unwrap_or_default() as u64;
    page.graphics().shapes().iter().find(|s| s.id == id).ok_or_else(|| tr_fmt!("No shape with id {}", id))
}

fn shape_mut<'a>(prj: &'a mut Project, a: &Args) -> Result<&'a mut Shape, String> {
    let i = editable(prj, a.req("page"))?;
    let id = a.int("id").unwrap_or_default() as u64;
    prj.pages[i].graphics_mut().shapes_mut().iter_mut().find(|s| s.id == id).ok_or_else(|| tr_fmt!("No shape with id {}", id))
}

/// The number (from 1) of the argument `name` as an index below `n`.
fn table_index(a: &Args, name: &str, n: usize) -> Result<usize, String> {
    match a.int(name) {
        Some(v) if v >= 1 && (v as usize) <= n => Ok(v as usize - 1),
        v if name == "point" => Err(tr_fmt!("No point {} (1 to {})", v.unwrap_or_default(), n)),
        v => Err(tr_fmt!("No segment {} (1 to {})", v.unwrap_or_default(), n)),
    }
}

fn role_name(r: graphics::segments::Role) -> &'static str {
    use graphics::segments::Role;
    match r {
        Role::Start => "start",
        Role::End => "end",
        Role::Corner(_) => "corner",
        Role::Centre => "center",
        Role::ArcStart => "arc_start",
        Role::ArcEnd => "arc_end",
    }
}

/// The segment table of a shape (numbers from 1, values rounded to 0.001).
fn segments_json(s: &Shape) -> Value {
    use graphics::segments;
    let r = |v: f32| (v as f64 * 1000.0).round() / 1000.0;
    let points: Vec<Value> = segments::points(s).into_iter().enumerate().map(|(i, (role, q))| json!({ "point": i + 1, "role": role_name(role), "x": r(q.x), "y": r(q.y) })).collect();
    let segs: Vec<Value> = segments::segments(s)
        .into_iter()
        .enumerate()
        .map(|(i, g)| json!({ "segment": i + 1, "from": g.from + 1, "to": g.to + 1, "length": r(g.length), "angle": r(g.angle), "editable": g.editable }))
        .collect();
    let mut out = json!({ "id": s.id, "kind": s.kind.name(), "points": points, "segments": segs });
    if let Some((start, end)) = segments::arc_angles(s) {
        out["start_angle"] = json!(r(start));
        out["end_angle"] = json!(r(end));
        out["sweep"] = json!(r(s.sweep));
    }
    out
}

fn set_shape_point(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let (x, y) = (num_in(a, "x", -NO_MAX, NO_MAX)?, num_in(a, "y", -NO_MAX, NO_MAX)?);
    let s = shape_mut(prj, a)?;
    let i = table_index(a, "point", graphics::segments::points(s).len())?;
    if !graphics::segments::set_point(s, i, p(x.unwrap_or_default(), y.unwrap_or_default())) {
        return Err(tr("The point cannot be moved there").to_string());
    }
    Ok(segments_json(s))
}

fn set_shape_segment(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let length = num_in(a, "length", 0.0, NO_MAX)?;
    let angle = num_in(a, "angle", -NO_MAX, NO_MAX)?;
    let s = shape_mut(prj, a)?;
    let segs = graphics::segments::segments(s);
    let i = table_index(a, "segment", segs.len())?;
    if !segs[i].editable {
        return Err(tr("This segment follows its points: move them instead").to_string());
    }
    graphics::segments::set_segment(s, i, length, angle);
    Ok(segments_json(s))
}

fn set_arc_angles(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let (start, end) = (num_in(a, "start", -NO_MAX, NO_MAX)?, num_in(a, "end", -NO_MAX, NO_MAX)?);
    let s = shape_mut(prj, a)?;
    if !graphics::segments::set_arc_angles(s, start, end) {
        return Err(tr("Only arcs and sectors have a start and an end angle").to_string());
    }
    Ok(segments_json(s))
}

fn insert_shape_point(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let s = shape_mut(prj, a)?;
    if !matches!(s.kind, ShapeKind::Polyline | ShapeKind::Polygon) {
        return Err(tr("Only polylines, polygons and splines take more points").to_string());
    }
    let i = table_index(a, "segment", graphics::segments::segments(s).len())?;
    graphics::segments::insert_point(s, i);
    Ok(segments_json(s))
}

fn remove_shape_point(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let s = shape_mut(prj, a)?;
    let i = table_index(a, "point", graphics::segments::points(s).len())?;
    if !graphics::segments::remove_point(s, i) {
        return Err(tr("Only a point of a polyline, polygon or spline can be removed, and two points of an open one and three of a closed one stay").to_string());
    }
    Ok(segments_json(s))
}


/// The kinds of shapes by their names in the commands.
const SHAPE_KINDS: [(&str, ShapeKind); 9] = [
    ("line", ShapeKind::Line),
    ("rectangle", ShapeKind::Rect),
    // The name `get_page` lists.
    ("rect", ShapeKind::Rect),
    ("circle", ShapeKind::Circle),
    ("ellipse", ShapeKind::Ellipse),
    ("arc", ShapeKind::Arc),
    ("sector", ShapeKind::Arc),
    ("polyline", ShapeKind::Polyline),
    ("polygon", ShapeKind::Polygon),
];

fn add_shape(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let i = editable(prj, a.req("page"))?;
    let name = a.req("kind").trim().to_ascii_lowercase();
    let kind = SHAPE_KINDS.iter().find(|(k, _)| *k == name).map(|(_, kind)| *kind).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown shape kind: {} (line, rectangle, circle, ellipse, arc, sector, polyline or polygon)", a.req("kind"))))?;
    let layer = graphics::new_item_layer(prj, "", graphics::GraphicKind::Shape);
    let mut s = Shape { kind, pie: name == "sector", layer, ..Default::default() };
    shape_args(prj, i, &mut s, a, true)?;
    s.id = prj.new_id();
    let out = serde_json::to_value(&s).unwrap_or_default();
    prj.pages[i].graphics_mut().shapes_mut().push(s);
    Ok(out)
}

fn update_shape(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let i = editable(prj, a.req("page"))?;
    let id = a.int("id").unwrap_or_default() as u64;
    let no_shape = || crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No shape with id {}", id));
    let mut s = prj.pages[i].graphics().shapes().iter().find(|s| s.id == id).cloned().ok_or_else(no_shape)?;
    shape_args(prj, i, &mut s, a, false)?;
    let out = serde_json::to_value(&s).unwrap_or_default();
    *prj.pages[i].graphics_mut().shapes_mut().iter_mut().find(|x| x.id == id).ok_or_else(no_shape)? = s;
    Ok(out)
}

/// Sets the points and the pen of the shape `s` on page `i` from the arguments (a new
/// shape: `new`, which needs its points); refuses what the kind cannot take.
fn shape_args(prj: &Project, i: usize, s: &mut Shape, a: &Args, new: bool) -> Result<(), String> {
    let pts = match a.value("points") {
        Some(_) => Some(raw_points(a, "points").into_iter().map(|[x, y]| on_page(prj, i, x, y)).collect::<Result<Vec<P>, String>>()?),
        None => None,
    };
    let radius = num_in(a, "radius", 0.0, NO_MAX)?;
    let sweep = num_in(a, "sweep", -360.0, 360.0)?;
    let angle = num_in(a, "angle", -360.0, 360.0)?;
    let spline = a.value("spline").and_then(Value::as_bool);
    // Only a change of the outline is checked: an imported shape keeps taking a new pen.
    let reshaped = new || pts.is_some() || radius.is_some() || sweep.is_some() || spline.is_some();
    let not_for = |name: &str| tr_fmt!("{} does not apply to this kind of shape", name);
    let round = matches!(s.kind, ShapeKind::Circle | ShapeKind::Arc);
    if radius.is_some() && !round {
        return Err(not_for("radius"));
    }
    if sweep.is_some() && s.kind != ShapeKind::Arc {
        return Err(not_for("sweep"));
    }
    if angle.is_some() && !matches!(s.kind, ShapeKind::Rect | ShapeKind::Ellipse) {
        return Err(not_for("angle"));
    }
    if matches!(s.kind, ShapeKind::Polyline | ShapeKind::Polygon) {
        s.spline = spline.unwrap_or(s.spline);
    } else if spline == Some(true) {
        return Err(not_for("spline"));
    }
    match s.kind {
        ShapeKind::Line | ShapeKind::Rect | ShapeKind::Ellipse => {
            if let Some(v) = &pts {
                let [from, to] = v[..] else { return Err(tr("Two points needed: the ends or the corners").to_string()) };
                (s.a, s.b) = (from, to);
            }
        }
        ShapeKind::Circle | ShapeKind::Arc => {
            let offset = s.b - s.a;
            match pts.as_deref() {
                Some([centre]) => (s.a, s.b) = (*centre, *centre + offset),
                Some([centre, on]) => (s.a, s.b) = (*centre, *on),
                Some(_) => return Err(tr("A circle, arc or sector needs its centre and a point on it, or its centre and a radius").to_string()),
                None => {}
            }
            if let Some(r) = radius {
                let towards = s.b - s.a;
                let dir = if towards.len() > 0.0 { towards * (1.0 / towards.len()) } else { p(1.0, 0.0) };
                s.b = s.a + dir * r;
            } else if new && matches!(pts.as_deref(), Some([_])) {
                return Err(tr("A circle, arc or sector needs its centre and a point on it, or its centre and a radius").to_string());
            }
        }
        ShapeKind::Polyline | ShapeKind::Polygon => {
            if let Some(mut v) = pts {
                v.dedup_by(|x, y| x.same(*y));
                if s.kind == ShapeKind::Polygon && v.len() > 1 && v[0].same(v[v.len() - 1]) {
                    v.pop();
                }
                match s.kind {
                    ShapeKind::Polygon if v.len() < 3 => return Err(tr("A polygon needs at least three points").to_string()),
                    _ if v.len() < 2 => return Err(tr("A polyline needs at least two points").to_string()),
                    _ => s.pts = v,
                }
            }
        }
        // A kind of a later version keeps its points, as it has no grips.
        ShapeKind::Other(_) if pts.is_some() => return Err(not_for("points")),
        ShapeKind::Other(_) => {}
    }
    if let Some(v) = sweep {
        s.sweep = v;
    }
    if reshaped {
        let flat = matches!(s.kind, ShapeKind::Rect | ShapeKind::Ellipse) && ((s.a.x - s.b.x).abs() < 1e-3 || (s.a.y - s.b.y).abs() < 1e-3);
        if flat || (matches!(s.kind, ShapeKind::Line | ShapeKind::Circle | ShapeKind::Arc) && s.a.same(s.b)) {
            return Err(tr("The shape has no size").to_string());
        }
        if s.kind == ShapeKind::Arc && s.sweep == 0.0 {
            return Err(tr("Arcs and sectors need a sweep other than 0").to_string());
        }
    }
    if let Some(v) = angle {
        s.angle = v;
    }
    if reshaped || angle.is_some() {
        let (w, h) = openecraft_core::frame::of_page(prj, i).size();
        let r = graphics::shape_bounds(s);
        let ok = |v: f32, max: f32| v.is_finite() && (-1e-3..=max + 1e-3).contains(&v);
        if !(ok(r.min.x, w) && ok(r.max.x, w) && ok(r.min.y, h) && ok(r.max.y, h)) {
            return Err(tr("The shape would leave the page").to_string());
        }
    }
    if let Some(t) = a.str("line_type") {
        s.dashed = match t.trim().to_ascii_lowercase().as_str() {
            "solid" => false,
            "dashed" => true,
            "dash_dot" | "dash-dot" | "dashdot" => return Err(tr("A shape draws dash-dot through its layer: put it on a layer with the line type dash-dot").to_string()),
            _ => return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown line style: {}", t))),
        };
    }
    if let Some(v) = num_in(a, "width", 0.0, 5.0)? {
        s.width = v;
    }
    if let Some(c) = a.str("color") {
        s.color = if c.trim().is_empty() { None } else { Some(hex_color(c)?) };
    }
    if let Some(f) = a.value("fill").and_then(Value::as_bool) {
        if f && !graphics::shape_closed(s) {
            return Err(tr("Only closed shapes can be filled").to_string());
        }
        s.fill = f;
    }
    if let Some(l) = a.str("layer") {
        if l.trim().is_empty() {
            s.layer.clear();
        } else {
            if let Some(problem) = graphics::layer_problem(prj, l) {
                return Err(problem);
            }
            s.layer = l.to_string();
        }
    }
    Ok(())
}

fn move_items(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let i = editable(prj, a.req("page"))?;
    let before = prj.pages[i].clone();
    let sel = openecraft_core::device_boxes::with_points(prj, i, &selection(&prj.pages[i], a)?);
    let d = snapped(a.num("dx").unwrap_or_default(), a.num("dy").unwrap_or_default());
    let keep = a.value("keep_connections").and_then(Value::as_bool).unwrap_or(true);
    routing::move_selection_keeping(prj, i, &sel, d, keep);
    if !inside_page(prj, i) {
        prj.pages[i] = before;
        return Err(tr("The items would leave the page").to_string());
    }
    Ok(json!({ "moved": sel.len(), "dx": d.x, "dy": d.y }))
}

fn move_wire_end(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let i = editable(prj, a.req("page"))?;
    let id = a.int("id").unwrap_or_default() as u64;
    let is_a = match a.req("end").trim().to_ascii_lowercase().as_str() {
        "from" => true,
        "to" => false,
        other => return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown wire end: {} (from or to)", other))),
    };
    let (x, y) = (a.num("x").unwrap_or_default(), a.num("y").unwrap_or_default());
    on_page(prj, i, x.into(), y.into())?;
    if !routing::move_wire_end(prj, i, id, is_a, p(x, y)) {
        return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No wire with id {}", id)));
    }
    let wires: Vec<Value> = prj.pages[i].wires.iter().filter(|w| w.a.same(p(x, y)) || w.b.same(p(x, y))).map(|w| json!({ "id": w.id, "from": [w.a.x, w.a.y], "to": [w.b.x, w.b.y] })).collect();
    Ok(json!({ "wires": wires }))
}

fn wire_settings(prj: &mut Project, a: &Args) -> Result<Value, String> {
    if let Some(v) = a.value("warn_moved").and_then(Value::as_bool) {
        settings::set(prj, settings::WARN_MOVED, if v { "true" } else { "false" })?;
    }
    let warn_moved = settings::get_bool(prj, settings::WARN_MOVED);
    let s = &mut prj.wire_settings;
    if let Some(k) = a.str("jump") {
        s.jump = JumpStyle::from_key(k).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown jump style: {}", k)))?;
    }
    if let Some(k) = a.str("jump_wire") {
        s.jump_wire = JumpWire::from_key(k).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown jumping wire: {}", k)))?;
    }
    if let Some(k) = a.str("tee") {
        s.tee = TeeStyle::from_key(k).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown T-connection style: {}", k)))?;
    }
    if let Some(v) = a.value("reroute").and_then(Value::as_bool) {
        s.reroute = v;
    }
    if let Some(k) = a.str("source_by") {
        s.source_by = SourceBy::from_key(k).ok_or_else(|| tr_fmt!("Unknown source rule: {}", k))?;
        openecraft_core::netlist::ends::align_routes(prj);
    }
    let s = &prj.wire_settings;
    Ok(json!({ "jump": s.jump.key(), "jump_wire": s.jump_wire.key(), "tee": s.tee.key(), "reroute": s.reroute, "warn_moved": warn_moved, "source_by": s.source_by.key() }))
}

fn align_items(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let i = editable(prj, a.req("page"))?;
    let how = Align::from_code(a.req("align")).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown alignment: {}", a.req("align"))))?;
    let sel = selection(&prj.pages[i], a)?;
    let n = arrange::align(prj, i, &sel, how);
    Ok(json!({ "moved": n }))
}

fn distribute_items(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let i = editable(prj, a.req("page"))?;
    let sel = selection(&prj.pages[i], a)?;
    let n = arrange::distribute(prj, i, &sel, !a.flag("vertical"));
    Ok(json!({ "moved": n }))
}

fn place_interruption_texts(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let symbols = prj.symbol_table();
    let i = editable(prj, a.req("page"))?;
    let side = match a.str("side") {
        Some(code) => Some(TextSide::from_code(code.trim()).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown side: {}", code)))?),
        None => None,
    };
    let sel = selection(&prj.pages[i], a)?;
    let (label_angle, xref_angle) = (num_in(a, "label_angle", -360.0, 360.0)?, num_in(a, "xref_angle", -360.0, 360.0)?);
    let along = a.value("along").and_then(Value::as_bool);
    if along == Some(true) && side.is_some_and(|s| !s.is_auto()) {
        return Err(tr("along needs the side auto").to_string());
    }
    if along == Some(true) {
        for s in prj.pages[i].symbols.iter().filter(|s| sel.contains(&s.id)) {
            if symbols.get(&s.sym).is_some_and(|d| s.func(&d) == Func::Interruption && !render::is_vertical_point(&d, s)) {
                return Err(tr_fmt!("Interruption point {} is not vertical: its texts already run along the conductor", s.id));
            }
        }
    }
    // `turned`: the place along the conductor for an angle given without offsets.
    let by_hand = |name: &str, angle: Option<f32>, now: TextPlace, turned: Option<TextPlace>| {
        let (x, y) = (a.num(&format!("{name}_x")), a.num(&format!("{name}_y")));
        if x.is_none() && y.is_none() && turned.is_some() {
            return turned;
        }
        (x.is_some() || y.is_some() || angle.is_some()).then(|| TextPlace {
            offset: p(x.unwrap_or(now.offset.x), y.unwrap_or(now.offset.y)),
            angle: angle.map_or(now.angle, |v| v.rem_euclid(360.0)),
            ..now
        })
    };
    let place_json = |t: TextPlace| json!({ "x": t.offset.x, "y": t.offset.y, "align": anchor_code(t.anchor), "angle": t.angle });
    let mut points = Vec::new();
    for s in prj.pages[i].symbols.iter_mut().filter(|s| sel.contains(&s.id)) {
        let Some(def) = symbols.get(&s.sym).filter(|d| s.func(d) == Func::Interruption) else { continue };
        if let Some(side) = side {
            s.set_text_side(side);
        }
        if let Some(along) = along {
            s.set_text_along(along);
        }
        let (label, xref) = render::interruption_places(&def, s);
        let turned = |angle: Option<f32>| angle.and_then(|v| render::turned_places(&def, s, v.rem_euclid(360.0)));
        let (label_turned, xref_turned) = (turned(label_angle).map(|t| t.0), turned(xref_angle).map(|t| t.1));
        if let Some(t) = by_hand("label", label_angle, label, label_turned) {
            s.label_place = Some(t);
        }
        if let Some(t) = by_hand("xref", xref_angle, xref, xref_turned) {
            s.xref_place = Some(t);
        }
        let (label, xref) = render::interruption_places(&def, s);
        points.push(json!({ "id": s.id, "name": s.label, "side": s.text_side.code(), "along": s.text_along, "label": place_json(label), "xref": place_json(xref) }));
    }
    if points.is_empty() {
        return Err(tr("None of the items is an interruption point").to_string());
    }
    Ok(json!({ "points": points }))
}

fn copy_items(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let i = editable(prj, a.req("page"))?;
    let sel = openecraft_core::device_boxes::with_points(prj, i, &selection(&prj.pages[i], a)?);
    let count = a.int("count").unwrap_or(1);
    if !(1..=100).contains(&count) {
        return Err(crate::coded(crate::ErrorKind::OutOfRange, tr("The number of copies must be between 1 and 100").to_string()));
    }
    let d = p(a.num("dx").unwrap_or_default(), a.num("dy").unwrap_or_default());
    let before = prj.clone();
    let ids = arrange::multiple_copy(prj, i, &sel, count as usize, d);
    if !inside_page(prj, i) {
        *prj = before;
        return Err(tr("The copies would leave the page").to_string());
    }
    Ok(json!({ "ids": ids }))
}

fn delete_items(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let i = editable(prj, a.req("page"))?;
    let sel = openecraft_core::device_boxes::with_points(prj, i, &selection(&prj.pages[i], a)?);
    ops::delete(&mut prj.pages[i], &sel);
    Ok(json!({ "deleted": sel.len() }))
}

fn restack(prj: &mut Project, a: &Args, front: bool) -> Result<Value, String> {
    let i = editable(prj, a.req("page"))?;
    let sel = selection(&prj.pages[i], a)?;
    Ok(json!({ "moved": ops::restack(&mut prj.pages[i], &sel, front) }))
}

fn route(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let symbols = prj.symbol_table();
    let i = editable(prj, a.req("page"))?;
    let (from, to) = wire_ends(prj, &symbols, &prj.pages[i], a.req("from"), a.req("to"))?;
    let area = openecraft_core::frame::of_page(prj, i).area();
    let path = routing::route(&prj.symbol_table(), &prj.pages[i], area, from, to);
    let ids = push_path(prj, i, &path,wire_policy(a.str("junction_policy").unwrap_or("inherit"))?);
    Ok(json!({ "ids": ids, "points": path.into_iter().map(xy).collect::<Vec<_>>() }))
}

fn autoconnect(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let i = editable(prj, a.req("page"))?;
    let ids: BTreeSet<u64> = match a.ids("ids") {
        v if v.is_empty() => prj.pages[i].symbols.iter().map(|s| s.id).collect(),
        v => v.into_iter().collect(),
    };
    let before = prj.pages[i].wires.len();
    routing::apply_autoconnect(prj, i, &ids);
    let added: Vec<u64> = prj.pages[i].wires[before..].iter().map(|w| w.id).collect();
    Ok(json!({ "ids": added }))
}

fn core_label_input(prj: &Project, a: &Args) -> Result<(usize, u64, bool, f32), String> {
    let pi = page_index(prj, a.req("page"))?;
    let id = a.int("id").unwrap_or_default() as u64;
    if !prj.pages[pi].cable_defs.iter().any(|d| d.id == id) { return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No cable definition {}", id))); }
    let gap = a.num("gap").unwrap_or(0.8);
    if !gap.is_finite() || !(0.5..=10.).contains(&gap) { return Err(crate::coded(crate::ErrorKind::OutOfRange, tr("Clearance must be between 0.5 and 10 mm").to_string())); }
    Ok((pi, id, !a.0.contains_key("before") || a.flag("before"), gap))
}

fn core_label_json(labels: &[render::CoreLabel]) -> Value {
    json!({"labels": labels.iter().map(|l| json!({"wire":l.wire,"text":l.text,"x":l.pos.x,"y":l.pos.y,"conflict":l.conflict})).collect::<Vec<_>>(), "conflicts": labels.iter().filter(|l| l.conflict).count(), "can_apply": !labels.is_empty() && labels.iter().all(|l| !l.conflict)})
}

fn preview_core_labels(prj: &Project, a: &Args) -> Result<Value, String> {
    let (pi,id,before,gap) = core_label_input(prj,a)?;
    Ok(core_label_json(&render::preview_core_labels(prj,pi,id,before,gap)))
}

fn align_core_labels(prj: &mut Project, a: &Args) -> Result<Value, String> {
    editable(prj,a.req("page"))?;
    let (pi,id,before,gap) = core_label_input(prj,a)?;
    let preview = render::preview_core_labels(prj,pi,id,before,gap);
    let applied = render::align_core_labels(prj,pi,id,before,gap);
    Ok(json!({"applied":applied, "preview":core_label_json(&preview)}))
}

fn cable_definition_input(prj: &Project, a: &Args) -> Result<(usize, P, P), String> {
    let i = page_index(prj, a.req("page"))?;
    let pts = raw_points(a, "points");
    let [[x0, y0], [x1, y1]] = pts.as_slice() else {
        return Err(tr("A cable definition needs a start and an end point").to_string());
    };
    let (from, to) = (on_page(prj, i, *x0, *y0)?, on_page(prj, i, *x1, *y1)?);
    if from.same(to) {
        return Err(tr("The cable definition line has no length").to_string());
    }
    if cabledef::crossed_wires(&prj.pages[i], from, to).is_empty() {
        return Err(tr("The cable definition line crosses no wire").to_string());
    }
    let cable = a.str("cable").unwrap_or_default();
    if !cable.is_empty() && prj.cable(cable).is_none() {
        if let Some(problem) = openecraft_core::ops::new_cable_problem(prj, cable) {
            return Err(problem);
        }
    }
    Ok((i, from, to))
}

fn assignment_json(plan: &cabledef::AssignmentPlan) -> Value {
    json!({ "crossed": plan.crossed.len(), "assigned": plan.kept.len(), "unassigned": plan.unassigned(), "free_cores": plan.free_cores.len(), "additional_cores": plan.missing.len(), "conflicts": plan.conflicts.len(), "can_apply": plan.can_apply(), "order": plan })
}

fn preview_cable_definition(prj: &Project, a: &Args) -> Result<Value, String> {
    let (i, from, to) = cable_definition_input(prj, a)?;
    Ok(assignment_json(&cabledef::plan(prj, i, from, to, a.str("cable").unwrap_or_default())))
}

fn apply_cable_definition(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let i = editable(prj, a.req("page"))?;
    let id = a.int("id").unwrap_or_default() as u64;
    let def = prj.pages[i].cable_defs.iter().find(|c| c.id == id).cloned().ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No cable definition {}", id)))?;
    if prj.cable(&def.cable).is_none() { return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No cable {}", def.cable))); }
    let preview = cabledef::plan(prj, i, def.a, def.b, &def.cable);
    let changed = preview.can_apply() && !preview.assignments.is_empty();
    cabledef::apply(prj, i, id);
    Ok(json!({ "changed": changed, "assignment": assignment_json(&cabledef::plan(prj, i, def.a, def.b, &def.cable)) }))
}

fn add_cable_definition(prj: &mut Project, a: &Args) -> Result<Value, String> {
    editable(prj, a.req("page"))?;
    let (i, from, to) = cable_definition_input(prj, a)?;
    let cable = a.str("cable").unwrap_or_default();
    let id = cabledef::add(prj, i, from, to, cable);
    let def = prj.pages[i].cable_defs.iter().find(|c| c.id == id).cloned().unwrap_or_default();
    let cores: Vec<Value> = prj.pages[i].wires.iter().filter(|w| !def.cable.is_empty() && w.cable == def.cable).map(|w| json!({ "wire": w.id, "core": w.core })).collect();
    let assignment = cabledef::plan(prj, i, def.a, def.b, &def.cable);
    Ok(json!({ "id": id, "cable": def.cable, "cores": cores, "assignment": assignment_json(&assignment) }))
}

fn add_connection_definition(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let i = editable(prj, a.req("page"))?;
    let (x, y) = (num(a, "x").unwrap_or_default(), num(a, "y").unwrap_or_default());
    let pos = p(x as f32, y as f32);
    let line = conndef::wire_at(&prj.pages[i], pos).map(|w| w.id);
    let line = line.ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No wire at {} / {} mm", mm(x), mm(y))))?;
    define_point(prj, i, line, pos, a)
}

fn place_definition_point(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let i = editable(prj, a.req("page"))?;
    let line = a.int("line").unwrap_or_default() as u64;
    if line == 0 {
        return plan_connection(prj, i, a);
    }
    let t = num(a, "t").unwrap_or(-1.0);
    if !(0.0..=1.0).contains(&t) {
        return Err(crate::coded(crate::ErrorKind::OutOfRange, tr("The share of the wire's length must be from 0 to 1").to_string()));
    }
    let w = prj.pages[i].wires.iter().find(|w| w.id == line).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No wire with id {}", line)))?;
    let pos = w.at_share(t as f32);
    define_point(prj, i, line, pos, a)
}

/// A point on no line for the connection from `from` to `to` (pre-planned, F06.8): it
/// gives that connection its values while it is not drawn. A connection planned already
/// keeps its point, which takes the values given.
fn plan_connection(prj: &mut Project, i: usize, a: &Args) -> Result<Value, String> {
    let end = |name: &str| -> Result<conndef::PinKey, String> {
        let text = a.str(name).unwrap_or_default();
        text.parse().ok().filter(|&e| conndef::locate(prj, e).is_some()).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No connection point {}", text)))
    };
    let (from, to) = (end("from")?, end("to")?);
    if from == to {
        return Err(tr("A connection needs two different connection points").to_string());
    }
    a.str("color").map(|v| wire_color(prj, v)).transpose()?;
    a.str("cross_section").map(cross_section).transpose()?;
    let class = class_arg(prj, a)?.unwrap_or_default();
    let text = |name: &str| a.str(name).unwrap_or_default().to_string();
    let fixed = a.str("number").is_some_and(|n| !n.is_empty());
    let key = connection::ConnectionKey::new(from.into(), to.into());
    let same = |c: &ConnDef| c.planned().is_some_and(|(f, t)| connection::ConnectionKey::new(f.into(), t.into()) == key);
    if let Some(pi) = prj.pages.iter().position(|pg| pg.conn_defs.iter().any(same)) {
        if prj.pages[pi].locked {
            return Err(openecraft_core::model::released::Refusal::of(prj, [prj.pages[pi].id]).refuse());
        }
        let cd = prj.pages[pi].conn_defs.iter_mut().find(|c| same(c)).expect("found above");
        for (name, field) in [("number", &mut cd.number), ("color", &mut cd.color), ("cross_section", &mut cd.cross_section)] {
            if a.str(name).is_some() {
                *field = text(name);
            }
        }
        if a.str("number").is_some() {
            cd.fixed = fixed;
        }
        if a.str("class").is_some() {
            cd.class = class;
        }
        return Ok(json!({ "id": cd.id, "wires_changed": 0 }));
    }
    let id = prj.new_id();
    prj.pages[i].conn_defs.push(ConnDef { id, from: Some(from), to: Some(to), fixed, number: text("number"), color: text("color"), cross_section: text("cross_section"), class, ..Default::default() });
    Ok(json!({ "id": id, "wires_changed": 0 }))
}

/// A new definition point at `pos` on the wire `line` (also where another one runs through the
/// same place) with the values of `a`, applied to its connection but for the number, which is
/// read from the point.
fn define_point(prj: &mut Project, i: usize, line: u64, pos: P, a: &Args) -> Result<Value, String> {
    a.str("color").map(|v| wire_color(prj, v)).transpose()?;
    a.str("cross_section").map(cross_section).transpose()?;
    let class = class_arg(prj, a)?;
    let open = openecraft_core::netlist::Netlist::build(prj, false);
    let mut cd = conndef::adopt_on(prj, &open, i, line, pos);
    if let Some(c) = class {
        cd.class = c;
    }
    for (field, name) in [(&mut cd.number, "number"), (&mut cd.color, "color"), (&mut cd.cross_section, "cross_section")] {
        if let Some(v) = a.str(name) {
            *field = v.to_string();
        }
    }
    cd.id = prj.new_id();
    let id = cd.id;
    prj.pages[i].conn_defs.push(cd);
    let changed = conndef::apply(prj, &open, i, id);
    Ok(json!({ "id": id, "wires_changed": changed }))
}

/// A connection symbol with its routing and the wires of its connection.
fn tee_json(prj: &Project, page: usize, j: &Junction) -> Value {
    let nl = openecraft_core::netlist::Netlist::build(prj, true);
    let open = openecraft_core::netlist::Netlist::build(prj, false);
    let conns = openecraft_core::netlist::connections(prj, &nl, &open);
    let pin = |p| openecraft_core::netlist::pin_designation(prj, p);
    let wires: Vec<Value> = junctions::connections_of(prj, &open, &conns, page, j).into_iter().map(|i| json!({ "from": pin(conns[i].a), "to": pin(conns[i].b) })).collect();
    let kind = match j.kind {
        JunctionKind::Tee => "t_junction",
        JunctionKind::Corner => "corner",
        JunctionKind::Crossing => "crossing",
        JunctionKind::Bridge => "bridge",
    };
    let mut v = json!({
        "id": j.id,
        "page": prj.pages[page].name,
        "x": j.pos.x,
        "y": j.pos.y,
        "kind": kind,
        "fits": junctions::fits(prj, &prj.pages[page], j),
        "routing": junctions::describe(j),
        "links": j.links().iter().map(|(a, b)| json!([a.name(), b.name()])).collect::<Vec<_>>(),
        "wires": wires,
    });
    match j.kind {
        JunctionKind::Corner => v["arms"] = json!(j.arms().iter().map(|d| d.name()).collect::<Vec<_>>()),
        JunctionKind::Crossing => {
            v["line"] = json!(if j.line() == TeeDir::Up { "vertical" } else { "horizontal" });
            v["variant"] = json!(j.variant);
            v["dot"] = json!(j.dot);
        }
        JunctionKind::Bridge => {
            v["direction"] = json!(j.dir.name());
            v["dot"] = json!(j.dot);
        }
        JunctionKind::Tee => {
            v["direction"] = json!(j.dir.name());
            v["variant"] = json!(j.variant);
            v["dot"] = json!(j.dot);
        }
    }
    v
}

/// The line of a crossing as given.
fn crossing_line(a: &Args) -> Result<Option<TeeDir>, String> {
    match a.str("line").map(|s| s.trim().to_ascii_lowercase()) {
        None => Ok(None),
        Some(s) if s == "vertical" => Ok(Some(TeeDir::Up)),
        Some(s) if s == "horizontal" => Ok(Some(TeeDir::Left)),
        Some(s) => Err(tr_fmt!("The line of a crossing is vertical or horizontal, not {}", s)),
    }
}

fn add_crossing(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let i = editable(prj, a.req("page"))?;
    let (x, y) = (num(a, "x").unwrap_or_default(), num(a, "y").unwrap_or_default());
    let pos = on_page(prj, i, x, y)?;
    let variant = match a.int("variant") {
        None => 2,
        Some(v @ 1..=2) => v as u8,
        Some(v) => return Err(tr_fmt!("Variant {} is not one of 1 to 2", v)),
    };
    let j = Junction { dir: crossing_line(a)?.unwrap_or(TeeDir::Up), variant, dot: a.flag("dot"), ..Junction::new(JunctionKind::Crossing, pos) };
    add_symbol(prj, a, i, j)
}

fn add_bridge(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let i = editable(prj, a.req("page"))?;
    let (x, y) = (num(a, "x").unwrap_or_default(), num(a, "y").unwrap_or_default());
    let pos = on_page(prj, i, x, y)?;
    let j = Junction { dir: tee_direction(a)?.unwrap_or(TeeDir::Up), dot: a.flag("dot"), ..Junction::new(JunctionKind::Bridge, pos) };
    add_symbol(prj, a, i, j)
}

/// The arms of a corner as given: a vertical and a horizontal direction.
fn corner_arms(a: &Args) -> Result<Option<(TeeDir, TeeDir)>, String> {
    let Some(text) = a.str("arms") else { return Ok(None) };
    let dirs: Vec<TeeDir> = text.split(|c: char| c == ',' || c.is_whitespace()).filter(|s| !s.is_empty()).map(|s| TeeDir::parse(s).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown direction {}: left, right, up or down", s)))).collect::<Result<_, _>>()?;
    junctions::corner_of(&dirs).map(Some).ok_or_else(|| tr_fmt!("The arms of a corner are one vertical and one horizontal direction, e.g. down left, not {}", text))
}

/// Adds a connection symbol and, when asked, the automatic connections to its arms.
fn add_symbol(prj: &mut Project, a: &Args, page: usize, mut j: Junction) -> Result<Value, String> {
    if prj.pages[page].junctions.iter().any(|o| o.pos.same(j.pos)) {
        return Err(tr("There is a connection symbol at this point already").to_string());
    }
    j.id = prj.new_id();
    let id = j.id;
    prj.pages[page].junctions.push(j.clone());
    let drawn = if a.flag("autoconnect") { routing::apply_autoconnect(prj, page, &BTreeSet::from([id])) } else { 0 };
    let mut v = tee_json(prj, page, &j);
    v["wires_drawn"] = json!(drawn);
    Ok(v)
}

fn add_corner(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let i = editable(prj, a.req("page"))?;
    let (x, y) = (num(a, "x").unwrap_or_default(), num(a, "y").unwrap_or_default());
    let pos = on_page(prj, i, x, y)?;
    let (v, h) = match corner_arms(a)? {
        Some(arms) => arms,
        None => junctions::arms(&prj.pages[i], pos).as_deref().and_then(junctions::corner_of).unwrap_or((TeeDir::Down, TeeDir::Right)),
    };
    add_symbol(prj, a, i, Junction::corner(pos, v, h))
}

fn tee_direction(a: &Args) -> Result<Option<TeeDir>, String> {
    match a.str("direction") {
        None => Ok(None),
        Some(d) => TeeDir::parse(d).map(Some).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown direction {}: left, right, up or down", d))),
    }
}

fn tee_variant(a: &Args) -> Result<Option<u8>, String> {
    match a.int("variant") {
        None => Ok(None),
        Some(v @ 1..=4) => Ok(Some(v as u8)),
        Some(v) => Err(tr_fmt!("Variant {} is not one of 1 to 4", v)),
    }
}

fn add_t_junction(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let i = editable(prj, a.req("page"))?;
    let (x, y) = (num(a, "x").unwrap_or_default(), num(a, "y").unwrap_or_default());
    let pos = on_page(prj, i, x, y)?;
    let dir = match tee_direction(a)? {
        Some(d) => d,
        None => junctions::arms(&prj.pages[i], pos)
            .as_deref()
            .and_then(junctions::stem_of)
            .ok_or_else(|| tr_fmt!("No three wires meet at {} / {} mm: give the direction of the stem", mm(x), mm(y)))?,
    };
    let j = Junction { pos, dir, variant: tee_variant(a)?.unwrap_or(3), dot: a.flag("dot"), ..Default::default() };
    add_symbol(prj, a, i, j)
}

fn update_connection_symbol(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let i = editable(prj, a.req("page"))?;
    let id = a.int("id").unwrap_or_default() as u64;
    let (dir, arms, line) = (tee_direction(a)?, corner_arms(a)?, crossing_line(a)?);
    let dot = a.value("dot").and_then(Value::as_bool);
    let Some(j) = prj.pages[i].junctions.iter_mut().find(|j| j.id == id) else { return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No connection symbol with id {}", id))) };
    // The parameters a kind has: the others are refused.
    let allowed: &[&str] = match j.kind {
        JunctionKind::Tee => &["direction", "variant", "dot"],
        JunctionKind::Corner => &["arms"],
        JunctionKind::Crossing => &["line", "variant", "dot"],
        JunctionKind::Bridge => &["direction", "dot"],
    };
    for name in ["direction", "variant", "dot", "arms", "line"] {
        if a.value(name).is_some() && !allowed.contains(&name) {
            return Err(tr_fmt!("A {} has no {}; it takes {}", junctions::kind_name(j.kind), name, allowed.join(", ")));
        }
    }
    let variant = match (j.kind, a.int("variant")) {
        (_, None) => None,
        (JunctionKind::Crossing, Some(v @ 1..=2)) => Some(v as u8),
        (JunctionKind::Crossing, Some(v)) => return Err(tr_fmt!("Variant {} is not one of 1 to 2", v)),
        _ => tee_variant(a)?,
    };
    if let Some((v, h)) = arms {
        *j = Junction::corner(j.pos, v, h);
        j.id = id;
    }
    if let Some(d) = dir.or(line) {
        j.dir = d;
    }
    if let Some(v) = variant {
        j.variant = v;
    }
    if let Some(d) = dot {
        j.dot = d;
    }
    let j = j.clone();
    Ok(tee_json(prj, i, &j))
}

fn list_connection_symbols(prj: &Project, a: &Args) -> Result<Value, String> {
    let page = a.str("page").map(|name| page_index(prj, name)).transpose()?;
    let list: Vec<Value> = prj
        .pages
        .iter()
        .enumerate()
        .filter(|(i, _)| page.is_none_or(|p| p == *i))
        .flat_map(|(i, pg)| pg.junctions.iter().map(move |j| (i, j)))
        .map(|(i, j)| tee_json(prj, i, j))
        .collect();
    Ok(Value::Array(list))
}

#[cfg(test)]
mod tests;
