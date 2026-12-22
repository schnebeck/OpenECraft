# Reports, forms and the project check

Reports as windows, CSV / Excel or live report pages, title blocks and report forms (also graphical and own drawn forms), and the project check with its message management.

## Reports

Table of contents, device list, bill of materials (with parts and prices),
terminal diagram, connection list, PLC assignment list, potential overview, cable
overview, cable diagram — in a window,
as CSV export, or inserted as live report pages.

The filter of the *Reports* pane finds a report by its title, its name or the
standards it follows, ignoring case, spaces and dashes: `VDE 0100 600`, `0100-600` or
`IEC 60364-6` find the three inspection and test reports, `ISO 13849` the safety
functions, `60909` the short circuit report (`list_reports` with `search` on the
command line).

The device list and the panel legend show the manufacturer, type number and order
number of the parts assigned to a device (columns *Manufacturer*, *Type number*,
*Order number*, shown when a listed part has a value). A device with several parts
has one row per part: its own values in the first row, the device tag in every row,
so that filters and sorting keep the parts with their device; a report form with
*Leave repeated values of the first column blank* shows the tag only once.

**Structure overview, cable and duct totals**: *Structure overview* lists every
identifier of the structure management and every code of the page aspects (`=POWER`,
`+CAB1`, `&EFS` …) with its description and the number of pages and devices using it,
the levels of the page tree first: the legend at the front of the documentation.
*Cable totals per type* sums the cable lengths per part (cables without a part per
type, cores and cross-section) with a total row; cables without a length add `+ ?`.
*Duct and rail totals (stock bars)* sums the cut lengths of the wiring ducts and
mounting rails of all enclosures per part and gives the bars to order: of the length
in the part's data `Stock length: 2000 mm`, else of the length of a part sold by the
piece, else of the panel rule *Stock length*; the pieces are cut from the bars longest
first, a piece longer than a bar takes whole bars. The busbar systems are listed too
with the panel rule *Busbar systems in the duct and rail totals*
(`panel_rules --busbars_in_totals true`). Report forms filter them by any
column, e.g. one aspect (`report --kind structure_overview`, `cable_totals`,
`ducts_rails_totals` on the command line).

**Copper bars**: the report *Copper bars* (`copper_bars`) lists the bent and drilled
copper bars of the layout (`add_copper_bar`) with profile, count, developed length, the
number of bends, holes and slotted holes, and their problems. On a report page it is a
drawing for the workshop, two bars a page: per bar its flat pattern with the outline,
the bend lines, the holes and slots with their sizes, dimensioned from the start of the
bar and from its lower edge, the bent shape with the outer length of each segment, and the bends with angle, direction (up or
down, edgewise to the upper or lower edge), radius and place in the order they are made;
a report form without *graphic* shows the list instead. The page is in the PDF and DXF
exports like every report page.

Cable sold by metre needs a positive length for its material quantity. A missing
length is shown as `?`; if other cables of that article have lengths, the row
shows the known quantity plus `?`. Prices and the report sum also indicate the
unknown portion. The cable check names each metered cable needing a length.
Cable counted by piece keeps its one-piece quantity when no length is supplied.

Cable parts may supply `Outer diameter: 6.3 mm` in their technical data. Selecting
the part applies this dimension to routing; a part without a valid dimension
returns to the estimate from its cores and section. `apply_cable_part` exposes the
same catalog operation through the shared command registry.
The cable picker includes project-local parts as well as the configured catalog;
local metadata and classifications take precedence for repeated article numbers.
`list_cable_parts` exposes the project and built-in choices to plugins and CLI/MCP.

**Distribution board overview** (report *Distribution board overview*,
`board_overview`): board by board – the cabinet a device is placed in, else the
location of its tag (`+UV1`) – every protective device fed from the mains, every
residual current and surge protective device and the main switches and switches on
the mains of the board, as a tree: every device below the one it is fed from in the
same board (the circuit breakers below their residual current device), in the order of
the schematic, so that it shows what switching off a residual current device cuts off;
on a page drawn with lines from branch to branch, the tags right after the lines. A device not placed in a cabinet belongs to the
board of the devices of the same function and location that are.
Each row has the kind (circuit breaker, fuse, motor protection switch, RCBO for a
breaker with a residual current function in its part or with the function definition of an
RCBO, also on a symbol of your own, arc fault detection device by the tech data
`Arc fault detection: yes` of its part (e.g. `GEN.AFDD-MCB-1PN-B16`, a circuit breaker
with arc fault detection; `no` overrides the description) or, for parts without it,
`AFDD` / `arc fault` in the description or tech data, residual current device, surge protective device, main switch, switch),
the type (`B 16 A`, `40 A RCD 30 mA`, the *Surge protection type*), the phases, the
residual current device protecting it, the function text (*Spare* when nothing is
connected behind it; without one what it feeds: `Socket outlet: -XD1 – -XD5`), the rooms
of its circuit, the cables leaving the board with their type and where it is drawn (a
click in the *Reports* pane jumps there). In the device properties (tab *Device*)
*Distribution board overview* shows any other device the user operates in a board
(e.g. a staircase timer) with *Show* and leaves one out with *Hide*; with *Automatic*
the part decides: its tech data `Distribution board overview: Show` or `Hide`, else its
functions (protective, residual current and surge protective devices, switches on the
mains of a board).

**Report pages** (*Page properties* of a report page, `set_report_page`): the groups
shown – boards, strips, cables … of the first column, ticked one by one or as a pattern
(`+UV1`, `-X*`) –, the columns shown (a tick per column), the aspects of the device
tags (*Tags shown as*: full tag, location and device …), the tree of a report that has
one (*As a tree*) and the graphical form or the table; these settings are the page's own, also on the pages
of a report block. *Form* comes first: with the graphic only the columns it can leave
out are offered (in the terminal diagram the potential, the function text and the
location), and hidden ones are left out of the graphic too. Texts too long for their column are wrapped (up to three lines).
*Continue on following pages* (`continue_report_page`) adds pages after the page for
the rows that do not fit and removes them again when the rows shrink (the page becomes
a report block that follows the project); *Every group on pages of its own* gives
every board or strip its own pages, switched on and off again in the page properties of
any of its pages (`set_report_page per_group= follow=`). Such a block is updated after
every change; other report blocks with *Follows the project* too. Its pages stay where
they are when they are moved (e.g. the page of a board into the section of its floor);
new pages come after the page before them.

**Report blocks by structure level**: the function (`=`) and location (`+`) a report
block gives its pages place it in the structure. `list_report_tree` lists the blocks as
a tree by these levels (function levels first, `=A1` above `=A1.P2`, then locations, in
the order of the structure management) with their pages; fixed pages output from
another project are marked `frozen`, those of a block this project does not have stand at
the level of their own structure. `update_report_level` generates the pages of the
blocks at a level and below it again (`--function A1`: `=A1` and `=A1.P2`, not `=A10`;
`--location` narrows it, neither: the whole project); the other blocks keep their pages
and fixed pages stay as they are. `delete_report_level` deletes the blocks of a level
with the pages they generated (`remove_report_block` removes one block and keeps its
pages); a locked or protected page refuses it. Each is one undo step. The *Report
blocks* pane shows the same tree, a block with the number of its pages and of its frozen
ones, and each level has buttons to generate its blocks again and to delete them.

## Forms

Title blocks are lists of lines, rectangles, texts with placeholders
(`{project}`, `{page}`, `{sheet}`, `{page.previous}` / `{page.next}`, `{rev.date}`,
revision tables with `{rev.1.name}`, `{rev.2.name}` …, user properties `{prop:Name}` …)
and images, edited in the title block editor and shared as files; one per project with an
override per page (built-in: Standard, Compact, None). Texts can be bold, italic and
rotated (e.g. 90° for texts running upwards) and have a width factor (0.8: the narrow
lettering of CAD title blocks); a maximum width shrinks longer values, measured with
the widths of the letters as the PDF and SVG exports draw them. A title block can be
read from a DXF or DWG drawing (`title_block_from_dxf` with the content of a DXF file,
`title_block_from_file` on the command line): the lines (with their weights), polylines
and texts (alignment, height, width factor) of a block or of the drawing inside a
rectangle, lines running over it cut at its edges, attributes as the placeholders given
for their tags (`DRAWINGTITLE1={page.description}`), nested blocks exploded, layers that
are not plotted left out. A rectangle lower than the title block area sits at its bottom
right; a higher one needs its height as the title block height of the plot frame
(`set_frame title_height=…`). An image element keeps
its own picture
(PNG, JPEG, e.g. the company logo, travelling with the title block file) or shows the
project logo of *Project properties › Logo* (e.g. the customer's, different in every
project), fitted into its rectangle with its aspect ratio; the cover page shows the
project logo above the project name or at a place of its own (*Project properties ›
Logo on the cover page*, `set_cover_logo`). Drawn report forms take the same elements.
In both editors a selected element shows grips: rectangles and images are resized at
their corners and edge middles, QR codes at their corners (they stay square), lines at
their ends; a round handle turns lines and texts in steps of 15° (1° with Alt held), and
the properties take the width and height of rectangles and images and the length of lines.
Every element can be limited to pages of some types (e.g. a field only on report
pages) or to a filled placeholder (e.g. the second row of a revision table only with
`{rev.2.name}`); lines, rectangles and texts get their own colour, lines and rectangles
dashes. **QR codes** encode a text with placeholders (e.g. a link to the project in the
document management with `{project}` and `{page}`). The title block of a page is its
own, else the one of its page type (*Title block by page type*), of its plot frame
(e.g. a narrower one for A4 portrait), the project default. `{rev.status}`,
`{rev.approved_by}` and `{rev.approved_date}` show the state of the revision workflow
and who approved the last revision.
**Plot frames** set the paper, the distance of the border from the paper edge (left and
right, top and bottom on their own if needed), the columns and rows of the cross
references and their strips, also repeated right of the drawing area and below it
(*Row labels also on the right*, *Column labels also at the bottom*; `set_frame` with
`margin_y`, `right_strip`, `bottom_strip`). A frame taken from a standard of the project
(*Standards* below) is listed with its standard and cannot be edited: copy it to change it.
*Column numbering* (`set_frame` with `column_numbering`) starts the columns again on every
page (*Start again on every page*), continues them over the pages of the project (*Over the project*) or over
the pages of the same structure (e.g. *Over the structure: Function*: the pages of `=A1`
count on together, `=A2` starts at 1 again). Pages without strips, such as the cover, add
no columns, and cross references name the columns the strips show. Special texts of the
frame: `{frame}`, `{frame.paper}`, `{frame.size}`, `{frame.columns}`, `{frame.rows}`,
`{frame.column.first}` and `{frame.column.last}` in title blocks; texts of a frame drawing
fill all title block placeholders and also take `{frame.column}` and `{frame.row}`, the
column and row at the text.
**Stamp**: a large text across every page that follows the revision workflow, e.g.
DRAFT while a revision is prepared, FOR APPROVAL in review, nothing (or AS BUILT) when
released (*Forms › Title blocks › Stamp*, `set_stamp`).
**Company library**: the project's own title blocks, report schemes, report definitions and plot frames are
published to the parts server and loaded into other projects (*Title blocks › Company
library*, `parts_company_forms` (`publish`); publishing needs the
right to edit catalogs); plot frames a standard of the project has are left out of a load
and named. Report forms choose the columns, their order (command `move_report_column` for the
built-in reports), the heading and
the rows per report page, the alignment of each column, columns summed in a total row
below the last row (with the unit of their values) and shaded every second row.
**Report definitions** (roadmap 3.20, first step): a report made of formats – the objects of one kind (pages, devices, functions, cables, parts, or the nets, PLC channels, hoses, tubing rows, PCT loops, markers, connections, terminals, plug pins, connection points, cable cores, routes, bundles, field cables, bonding conductors and points, terminal strips or strip elements of the analysis) that a filter keeps, sorted by formats, with a column per format; a column marked optional is left out when it is empty in every row. Group formats make one row of all objects that give the same values; a column then shows the value of the first of them or an aggregate (`count`, `sum`, `min`, `max`, `avg`, or `list` of the different values), and a total row can follow. A set of each object (`each`, such as `connection_points`, `device_functions` or `device_parts`, a part per part reference of the device, with a filter if needed) gives a row per element instead (none for an object whose set is empty), where names are read at the element first and then at the object (at a part, `quantity` is that of the reference as entered: the bill of materials also counts the terminals of a strip and the components of an assembly and leaves parts out); the filter of the definition is read at the object. A row leads to its page, function, device (its main function) or cable (its definition line), that of an element to its function; a column marked `tags` holds device tags, one marked `device_links` lists tags that link to their devices on report pages. `define_report` stores a definition in the project (one of the same name is replaced), `list_report_definitions` lists them and `delete_report` deletes one that no report block or page uses; every stored definition is a report of its name in the *Reports* pane, `list_reports`, `report --kind`, report pages and report blocks. A definition can name a code step of a plugin (`code`, listed by `list_report_steps`) that turns its table into the table shown, for what formats cannot express; without that plugin, or when the step fails, the report says so and its report blocks keep their pages; it never shows the table without the step. A definition of a newer version (an unknown object kind or aggregate) is kept as it is and says so too. The *Report designer* pane (*Project data › Reports*) edits the same definitions: the objects, filter, rows per element, groups, sorts, columns and code step, with a preview of the first 50 rows; *Save* stores the definition as `define_report` does, one undo step. The preview is made beside the window once typing pauses, with the code step. The draft of a project window stays until the project is closed; a change of the stored definition by undo or another user is shown, or said when the draft has changes. A definition that report blocks or pages use keeps its name. `run_report_definition` runs one given as JSON without storing it (and without its code step); the table of contents runs from a definition with the same rows as the built-in report. A net (`"root": "net"`) has the properties `name`, `named` (a potential name), `type`, `kind`, `voltage`, `color`, `cross_section` (of its potential; `type` as it is shown, `kind` as it is stored: `L`, `N`, `Pe`, `DcPlus`, `DcMinus`, `Signal` or `Other`), `connection_points` and `pages`, besides the properties of the project (`project.name`), and leads to its potential symbol; with the filter `named` it gives the rows of the potential overview. A PLC channel (`"root": "plc_channel"`, read as `address` or `plc.address`) has the properties `card`, `address`, `type` (DI, DO, AI, AO or IO), `function_text`, `connected`, `location`, `symbolic`, `data_type`, `channel`, `terminal`, `station`, `controller`, `rack`, `slot`, `byte` and `bit` (the station of the card and the controller whose address space it uses; `byte` and `bit` are the numbers of the address), besides the properties of the project, and leads to its symbol; it gives the rows of the PLC assignment list. A hose (`"root": "hose"`) has the properties `number`, `from`, `to`, `medium`, `medium_code`, `size`, `color`, `length` (a length in metres, the set one or else that of the panel layout, empty when neither is known), `page`, `routed` (the length is that of the layout), `cut_length`, `type`, `kind`, `part`, `fitting_from`, `fitting_to`, `pressure`, `bends` and `length_text` (the length as the list shows it: `1.20`, `–` without one), and leads to the symbol at its first end; it gives the rows of the hose list, whose total is the `sum` of `length`. A row of the tubing list (`"root": "tubing"`) has the properties `type`, `kind`, `size`, `medium`, `medium_code`, `part`, `pieces`, `length`, `length_text` (the length as the list shows it: `1.20`, `–` without one), `bends` and `fittings`. At both, `medium_code` (`compressed_air`) and `kind` (`hose`, `tube` or `pipe`) are the medium and the type in every language; `if(length, format(value_of(length), "0.00"), "–")` shows a length as the lists do. A PCT loop (`"root": "pct_loop"`, read as `name` or `loop.name`) has the properties `name`, `description`, `functions`, `variable`, `range`, `devices`, `status`, `status_code` (`planned`, `in_engineering` or `engineered`, in every language), `variable_code` (the function letter, `T`), `defined` (planned, not only found in the P&ID) and `missing` (its devices that are not in the schematic yet), and leads to its first instrument; `functions`, `devices` and `missing` are lists (`"-K1" in devices`); it gives the rows of the PCT loop list. A marker (`"root": "marker"`, read as `text` or `marker.text`) has the properties `material`, `category`, `category_code` (`device`, `terminal`, `wire` or `cable`, in every language), `text`, `count` (a number) and `enclosure`, and `group`, what it belongs to; it gives the rows of the marking report, and the `sum` of `count` grouped by `material` gives the pieces of marker material. A connection (`"root": "connection"`, read as `from` or `connection.from`) has the properties `key` (its two connection points, as `list_connections` gives it; parallel cores or cables between the same points give rows with the same `key`, each with its own values), `number`, `potential`, `from` and `to` (the connection points), `from_device`, `to_device`, `page` and `to_page` (where its source and target ends are drawn), `color`, `cross_section`, `cable`, `core`, `wire_type`, `harness` and `route_traced` (its wires are drawn from end to end; otherwise, in a net of three or more points, the pair can come from the order of the pages alone), besides the properties of the project, and leads to the symbol at its source end; it gives the rows of the connection list. A terminal (`"root": "terminal"`, read as `strip` or `terminal.strip`) gives a row per connection on its external and internal side, or one row without a target when nothing is connected; it has the properties `strip`, `terminal`, `side`, `side_code` (`external` or `internal`, in every language), `target`, `number`, `cable`, `core`, `color`, `cross_section` and `page` (of the target), and leads to its symbol; it gives the rows of the terminal connection diagram. A plug pin (`"root": "plug_pin"`) has `plug` and `pin` in place of `strip` and `terminal` and the `side_code` `socket` or `pin`, and a connection point of a device (`"root": "connection_point"`) has `device`, `point` and `function` (the name of its symbol), `symbol` (its key, in every language) and no `side`; they give the rows of the pin and the device connection diagram. A core (`"root": "cable_core"`, read as `core` or `cable_core.core`) has the properties `cable`, `type`, `length` (of the cable, a length in metres, empty when not set), `length_text` (as the report shows it), `source`, `core`, `target`, `number`, `potential`, `cross_section` and `reserve` (true for a core with nothing connected, whose `potential` is `Reserve` in the language of the report), and leads to the symbol at its source; it gives the rows of the cable connection diagram. A route (`"root": "route"`, a wire, cable or tube routed in 3D) has the properties `kind`, `designation`, `from`, `to`, `class`, `enclosures`, `length`, `cut_length` and `free_air` (lengths in mm, empty when it is not routed), `length_text`, `cut_length_text` and `free_air_text` (as the list shows them, `–` when it is not routed), `bundles` (how many it runs in), `routed` and `status`; it gives the rows of the routing list. A bundle (`"root": "bundle"`) has `name` (`B1`), `items`, `diameter` and `length` (in mm) with `diameter_text` and `length_text`, `classes` and `contents` (lists), `branches` and `cable_ties`; it gives the rows of the bundle list. A field cable (`"root": "field_cable"`) has `cable`, `from`, `to`, `class`, `route` (its segments), `network`, `length` and `cut_length` (in metres, empty when it is not routed) with `network_text`, `length_text` and `cut_length_text`, `routed` and `status`; it gives the rows of the field cable routing. The bonding (`"root": "bonding"`) has a row per bonding conductor, then one per bonding point (`point`); it has the properties `from`, `to`, `kind`, `cross_section`, `length` (in metres) and `length_text`, `part`, `point`, `bonded` (the point reaches the main earthing terminal) and `state` (that in the language of the report); `if(point, state, part)` gives the last column of the equipotential bonding. These rows lead nowhere. A terminal strip (`"root": "terminal_strip"`, read as `strip` or `terminal_strip.strip`) has the properties `strip`, `description`, `enclosure`, `terminals`, `spares`, `connected` and `jumpers` (numbers), `length` (on the rail, in mm) and `length_text` (as the overview shows it), `parts` and `pages`, and leads to its first terminal; it gives the rows of the terminal strip overview. A strip element (`"root": "strip_element"`) is a terminal, a spare terminal, an end bracket or an end plate on the rail; it has the properties `strip`, `number` (its position on the strip), `element` (as it is shown), `kind` (`terminal`, `spare`, `end_bracket` or `end_plate`, in every language), `designation`, `jumper` (the jumper at its first level), `part`, `width`, `start` and `end` (in mm, along the strip) with `width_text` and `place` (as the line-up shows them), and a terminal leads to its symbol; it gives the rows of the terminal line-up.
**View definitions** (roadmap 2.41, first step): a navigator, tree or list of objects as a definition – the devices
(other kinds of objects follow) that a filter keeps, grouped level by level: by `structure`, with a device also
below its further designations, by `type`, or by the value of a format such as `{"format": "device.location"}`.
Without levels the view is a list. `leaf` gives the title of an object, `sorts` the order and `columns` further
texts, all as formats; each of the `inputs` is a text that keeps the objects containing it. Six views are
built in, `devices_by_structure`, `devices_by_type`, `connections` (the numbering units of the connections, root
`wire_unit`, made from the analysis), `cables`, `messages` (the messages of the check, root `issue`) and `comments`
(the comments of the review, root `comment`), and plugins can bring more. `define_view` stores a view in
the project (one of the same name is replaced, the name of a built-in view is refused) and `delete_view` deletes
one; the project folder keeps each in a file of its own. `list_views` lists all views, and `run_view` shows one
group of a view, also of one given as JSON without storing it: the groups below it with their number of objects and
the objects directly in it. The `path` of a group, given as `group`, shows that group; `inputs` and `work_area`
narrow the view. The Pages pane draws the built-in views `pages` and `pages_by_structure`, which group the
pages by `section`, `page_tree` and `panel_layout`; the Connections and Cables panes draw the views `connections`
and `cables`, the Messages pane and the list of the Review pane the views `messages` and `comments`.
**Graphical forms**: a report form of the terminal, cable or plug diagram or the PLC
assignment can switch to its graphical form – the strip drawn with a box per terminal (levels marked), end
brackets and end plates, jumper bridges and the external and internal targets with
potential, function text and linked location; or each cable as a band with its cores
from end to end (potential, wire number, reserve cores dashed); the plug diagram as
a housing with socket and pin half per pin; the PLC assignment as a module per card
with the inputs coming in from the left and the outputs going out to the right.
**Drawn forms**: any report (also those of plugins) can be drawn with an own form –
graphics drawn once per page and a row drawing repeated for every row, downwards for
lists or sideways (e.g. one terminal beside the other); its texts take the columns as
placeholders (`{Device tag}`, `{Part number}` …), `{report}` and the title block
placeholders. The form editor (*Report forms › Own drawn form*) starts from the
report's table and shows the page with its real rows while lines, rectangles and
texts are added and dragged.

![The graphical form of the terminal diagram with end brackets, end plates and the targets of every terminal](../images/terminal-diagram.png)

## Project check

Aux functions without main function, duplicate main functions,
open connection points, unpaired interruption points, short circuits between
potentials, duplicate terminal numbers / PLC addresses, devices without part, more wires
at a connection point than its clamp takes or wires too thin or too thick for it (check
*Wires at connection points*, by the connection point data of the parts, e.g. from EDZ
files).
**Message management** (in the spirit of EPLAN's check schemes): every message has
a code per kind (`wires.3f9a1c`, the same in every language) and a fingerprint per
occurrence. Right click a message in the Messages pane to accept it as checked (hidden
and not counted until it changes), to change the level of its kind (error, warning,
note, off) or to switch its check off; the settings (⚙) list the checks, changed
levels and accepted messages (with note, user, date and whether they are still
reported). *Accept with a reason* in the same menu records why; the hover of an accepted
message tells who accepted it, when and why. An accepted message stays accepted while its
check finds it about the same objects, also after a rename; with *Show accepted messages
again when their text changes* in the settings it comes back as open once it says something
else (a device or pin renamed, a value changed), and its hover tells what it said.
The tab filters by level, page and text and exports the messages as CSV.
The settings are stored with the project; the checks switched off and the changed
levels are exchanged as a **check scheme** file (JSON) between projects. A check scheme
is a library item of the project: per check whether it runs, the level of its messages and
its category, per kind of message its level; the project uses one of them, and the settings
change that one. The checks switched off and the levels of a project of an earlier version
become its scheme `project`, and a scheme file imports into a scheme. The project names the
scheme it uses by its ID, so a rename changes nothing else; a scheme copied from a master
library keeps its ID and the level it came from (`company` or a standard), and a library sync
matches it by that ID. Per kind of message or check a scheme also sets the type of check:
`offline` (on a check run, the default), `online`, `module`, `none` (the level off) or `prevent`: an
edit that makes a new message of a kind set to prevent is refused, naming page, device and
position (error code `conflict`); messages already there block no other edit. A scheme may keep the checks of some trades only
(`electrical`, `fluid`, `process`, `installation`, `mechanical`): the checks of the others do not run under it, those of no
trade always do. Commands:
`list_checks`, `check_settings`, `set_check`, `set_message_level`, `set_message_type`, `accept_message`,
`reopen_changed_messages`, `list_check_schemes`, `define_check_scheme`, `use_check_scheme`, `set_check_scheme_trades`, `delete_check_scheme`;
tools `export_check_scheme`, `import_check_scheme`; `check` shows codes and
fingerprints.

**In the web editor** the check runs in a worker beside the page, so the page keeps
answering while it runs; *Cancel* beside *Checking the project* in the status bar stops
it at once. The results shown are then those of an earlier state: the counts in the
status bar and the title of the Messages pane carry a "?", the pane does not export
them, and *Check again* checks the project as it is now. After pages, devices or wires
were added or deleted, messages that point at a place are hidden until the project is
checked again. On every platform, while a check runs or after it was cancelled, the
check settings do not tell whether an accepted message is still reported.

**Scoped check runs**: *Check part of the project* in the *Messages* pane checks the entire
project again, and while the messages are of an earlier state (the check was cancelled or
still runs) also this page, the selection or only the accepted messages: the messages of
that part are those of the project as it is now, the others stay as they were until the next
check of the whole project. The tool `check` takes the same scope: `pages`, `structure` (the
pages of a structure node such as `=A1+L1` or `==PRD`), `device` (the symbols of a device or
the cable definitions of a cable) or `ids` (objects), `entire_project` (the whole project
whatever the scope), `completed_only` (only the accepted messages: those still found stay,
those of the scope no longer found are listed as `resolved`) and `scheme` (a check scheme
of the project by its name or ID, a check scheme file or its JSON, for this run only: two
schemes of one project give their own messages for the same project), and `fail_on` (`error` or `warning`: the tool fails when a message of that severity or a higher one is open, with the result as JSON on the last line, for scripts and CI). A local check that has an entry for some pages
(`readability`) is computed only for the pages of the scope;
every other check runs whole and
keeps its messages on the pages or objects of the scope,
so a message without a page is only part of a run of the whole project.

**Page numbers and interruption points.** The check *Page numbers used more than once*
(`page_numbers`) warns about a page whose full name, its designation and number, an earlier
page has: cross references cannot tell the pages apart. Pages of different designations
may share a number (`&EFS/1`, `&EMA/1`). The check
*Directions of interruption points* (`interruption_directions`) warns, when interruption
points run from page to page, about a point set to incoming on the first page of its name
or to outgoing on the last, and about one whose next (or previous) page of the name has no
point that comes in (goes out) there; the points of the first page count as going out and
those of the last as coming in, whatever their arrows. Interruption points without a counterpart and
symbols that are not defined are reported by the check *Devices and connection points*.

**Standards** (check `standards`): a project can look its plot frames, 3D macros, page
templates and plot style table up in an ordered list of standards in front of General
(`set_standards`). The check warns when a plot frame the pages use comes from a standard
further down the list than the first that has items of its kind, so
that a frame of a lower standard is not taken by mistake; an item pinned to a standard
(`pin_library_item`), also to General, is taken on purpose and not reported.

**Readability** (check `readability`, *Readability of the pages*): the schematic, overview
and graphics pages are drawn as they are printed, one at a time, and the check warns
where a text of one item overlaps a text of another (two tag blocks), or lies on a wire,
a line or the graphics of another symbol. The texts are measured with the widths of
the PDF export, from the baseline to the height of the capitals. The texts and lines of
one item never count against each other: a symbol draws its connection point
designations at its pins and its texts inside it by design. The message names the
item (its tag or its text) and what it runs into: a text, a symbol, a wire by its
number, or a line by where it is; a click selects the item.

The check also warns where a text runs into the title block or leaves the drawing area:
the inside of the border and of the column and row strips, above the title block, down to
the border on a page without a title block. On a page whose plot frame is hidden it is the
whole sheet; in a frame with a drawing of its own it is everything inside the margins. The
texts of the plot frame and the title block are never reported. A text smaller than the
minimum height is reported too, once per item with its smallest text: below the least height
as an error, below the minimum as a warning. The texts that are part of the graphics of a
symbol (qualifiers such as `I>` or the letters of a meter, IEC 60617) are held to the least
height only. Three settings hold the limits, for the project or a level above it
([settings levels](../command-line.md)): `project.min_text_height_floor` (the least height in
mm, 1 without a value), `project.min_text_height` (the minimum in mm, 1.8 without a value: the
smallest nominal height of ISO 3098; 0 switches either off; a least height above the minimum
wins) and `project.text_clearance` (the space in mm the texts of two items must keep, 0
without a value: only overlaps are reported). They are among the properties of the project.

The size of a text is its nominal height h of ISO 3098: the height of its capitals in mm on
paper. The editor, the SVG, PDF and DXF exports draw every font so that its capitals are that
high (Helvetica and Arial at about 1.39 times the size as their font size, egui's Ubuntu at
about 1.44 times). A project made before text sizes were heights of the
capitals asks once on opening what becomes of its sizes: scaled so that the texts print as
high as before (each size times 0.8975, 1.25 × 0.718), scaled and rounded to 0.1 mm, or kept
(the texts then print about 11 % larger). The answer is one step of the undo history; the
command line names the command `upgrade_text_heights` (`mode` `scale`, `scale_round` or
`keep`) instead of asking.
