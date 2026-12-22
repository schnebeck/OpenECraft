# Getting started: from the first page to the bill of materials

This tutorial walks through a small control circuit in OpenECraft: pages, symbols,
wires, devices with parts, terminals, a PLC, the project check, reports, the panel
layout and the output. Commands are written as *Tab › Command*: the tabs of the
ribbon at the top hold the commands by topic, *File* opens the backstage view with
new, open, save, import, export and print. Every command is also found by its name
with *Find a command* (Ctrl+Shift+P), Alt shows the key tips of the ribbon and F1
opens the help of the pane in use. The user interface is available in English,
German, French, Spanish and 16 further languages (*View › Language*); the names below
are the English ones.

The fastest way to see everything at once is *File › New › Open demo project*: a conveyor
control with power and control circuits, terminals, a cable, a PLC, a harness and a
panel layout. Most steps below can be tried on it.

## 1. A new project

- *File › New › New project* starts an empty project with one schematic page; the
  templates below it start from a built-in template (IEC or NFPA style frames,
  structure, potentials) and *From a template file…* from any saved project.
  The **welcome page**, a tab beside the page where the editor opens, shows the same
  choices, the projects opened last beside the demo and the example projects, the
  chapters of this tutorial and what is new (*File › Settings › On startup* reopens the
  last project and switches the welcome page off). *File › Open project* lists the recent
  projects by the day they were last opened and the projects of the project server.
- *Project data › Project properties…* holds the project data shown in the title
  blocks (name, customer, creator) and the default plot frame and title block.
- The project is saved as one `.oec` file (*File › Save*, Ctrl+S). In the browser the
  project is kept as a project folder in the browser's private file system, written file by
  file (a project an earlier version kept in the browser storage moves there), and
  downloaded with *File › Download project*. A project folder (`.oecproj`) opened there is
  copied into that file system and saved on every change (*File › Save* downloads nothing for
  it); *File › Open project* lists it.
  For version control (git) the desktop version also saves it as a split project
  (*File › Save as split project…*): a folder with the index `<name>.oecp` and one
  small file per page, device and part, so a change touches only the files it concerns.
- The first *File › Save* of a new project on the desktop writes a **project folder** `Name.oecproj` (the folder holds the file `Name.oecproj` with the name, file format, project ID and
  standards, `project.json`, the folders `pages`, `data`, `documents` for embedded
  files, `models` and, once the project uses them, `library` with one file per part, symbol, title block, plot frame, report scheme, macro, property arrangement, function definition, property definition, global replacement table, page template, layer, report form, rule set, labeling scheme and report definition, and one each for the plot style table and the dictionary, in `library/general/<kind>/`). From then on a project folder is saved on every change, also undo and redo: there is nothing more to save, and *File › Save as…* writes a new folder. That folder is a project of its own with a new project ID. A folder copied by hand (in the file manager) keeps the ID of its original: opened while the original is still where this computer last opened it, the editor asks whether the copy gets a new project ID (*Give new ID*) or keeps it (*Keep*, for a copy that is to go on as the same project); *File › Project information › New project ID* gives one later. A moved folder is not asked about, nor is any folder inside a git work tree, where a copy cannot be told from a clone. The folder this computer opened first counts as the original. *Archive project…* (`.oecz`) packs the folder, with its
  `library` files, into one file to send. Limits: a save writes several files one after
  the other and is not journaled across them yet, so a crash in the middle of a save can
  leave a mix of old and new files; keep a copy or use git. Before the first change of a
  day the folder keeps one backup of its project files, `backup.oecz` (opened like any
  archive; one taken by another version is kept for seven days). The published builds (built with a build ID, `OPENECRAFT_BUILD_ID`) also keep the project as read in `.cache/` (a file per user) when they open a folder to edit it and when they write it whole (`save_project` of the command line, a conversion in place), so that the next open of a folder left unchanged since is faster. The editor keeps it beside its window, so that neither the open nor a change waits for it: after the changes written to the folder at most once a minute and when it closes, always the project as the files hold it, never a change not written yet; it also reads a folder beside its window. The first open after a git checkout or pull, or after changes the editor did not keep, reads only the files changed since (all files but the pages when one of the other files changed) and keeps them again. The open of an older format and a tool that only reads a folder (the project management, `show_file`, `find_device`, a project read from a folder for a comparison, a project template or a subproject, a conversion into another file) keep none; an export runs on the open project, whose open keeps one. The cache files of other users not written for 30 days are removed. That folder may be deleted at any time and never goes into an archive or backup. A folder in which a git
  merge left a file with both versions, or a file that is no valid JSON, is not opened:
  the message names the file and the date of the backup. When files changed since the app
  last wrote them (a merge, a pull) and the project data has errors, opening warns;
  *Projects › Verification › Verify project* shows and repairs them. The
  web version keeps its single file.
- *File › Close project* (Ctrl+Shift+F4) closes the project, asks to save unsaved
  changes and closes its schematic pages, panel layouts and tools: their panes stay
  empty in their places, with the welcome page in front, until a project is opened or
  started.

## 2. Pages and structure

- The *Pages* navigator on the left lists the pages; *Home › New schematic page* adds
  one after the current page, *Home › New page* the other kinds: cover sheet, overview,
  graphics, document (an embedded PDF or image), report and mounting layout pages.
  The pages opened lately are tabs above the page (Ctrl+Tab switches).
- *Home › Page properties* (or a right click on a page) gives a page its description
  and its structure: the function (`=A1`) and location (`+CAB1`). Devices placed on
  the page take this structure (`=A1+CAB1-K1`); on the page only the part that
  differs is shown. The page properties open as a tab beside the
  properties at the right, and they always show the page chosen.
- The tree button of the *Pages* navigator groups the pages by structure; *Home ›
  Renumber pages…* renumbers them. *Home › New sub-page* inserts `3.1`, `3.2`, …
  after the current page; renumbering keeps them sub-pages of their page.
- *Home › New section* structures the pages like directories: a section holds pages
  and subsections, and the page names start with its number (`2.3.1` is page 1 of
  section 2.3). In the *Pages* navigator, drag a page between two pages or onto a
  section (or choose its *Section* in the page properties) to move it there, and drag
  a section between sections or onto another one; the line or frame shows where it
  lands, the label at the pointer the name it gets, a collapsed section opens when the
  drag is held over it, and the empty space below the list is the top level. A right
  click on a section adds pages and subsections, moves, renumbers or deletes it, and
  the pages follow.
  *Renumber pages…* counts again in every section and can number the sections
  1, 2, 3 … first. Once a project has sections, sub-pages are lettered (`2.3.1.a`).

## 3. Placing symbols

- The *Insert center* on the right (*Insert › Insert center*, Ins) finds symbols of all
  libraries (IEC 60617, NFPA, fluid power, P&ID, installation plan, …), macros,
  devices from parts and unplaced functions; `*` and `?` are placeholders. Click an
  entry, then click into the page to place it. Placing continues until Esc or a right
  click. The star keeps an entry among the favorites; the ones used last come first.
  *Move up* and *Move down* in the context menu of a favorite change their order.
- R rotates and M mirrors the symbol being placed (or the selection). Keys can be
  changed in *File › Settings › Keys and gestures*, like the mouse buttons and modifiers.
- Device tags are assigned automatically from the identifying letter (`-K1`, `-S2`).
  To place contacts of a contactor, select its coil first: contacts placed then
  belong to it and get the next free numbers (13/14, 21/22, …). Contacts and coils
  show their cross references (`/3.4`) live.
- Select a symbol to edit it in the *Properties* pane on the right: its tabs hold the
  tag, function text and connection point designations (*Device*), the placement of
  its texts (*Display*), the parts of the device (*Parts*), further properties and the
  connections with the cross references. F2 or a double click shows the same in a
  window; a right click on the page offers the commands for the selection.

## 4. Wires and potentials

- W (*Insert › Wire*) starts the wire tool: click the start, intermediate corners and
  the end; Space switches the corner direction, Enter or a double click ends the wire,
  Esc or a right click ends the tool. A wire ending in empty space is reported by the
  check *Open wire ends*. With *Edit › Auto-connect* on, symbols placed in line with
  others are connected automatically. A symbol placed or moved onto a straight wire is
  inserted into it: the wire is cut at its connection points.
- Potentials (`L1`, `+24V`, `0V`, …) are potential symbols (*Insert › Potential* or the
  *Potentials* library); *Connections › Potentials* defines their kind, voltage, wire
  colour and cross-section. The *Unplaced* navigator lists defined potentials not on
  any page yet.
- Interruption points (*Insert › Interruption point*) carry a net across pages; their
  cross references are set in *Connections › Cross references…* (star or chain). In a
  chain a point whose arrow points right or down goes on to the next page; *Direction
  in a chain* in its properties makes it incoming or outgoing whatever its arrow.
- *Connections › Wire numbering…* numbers the connections (per potential, per page,
  formats such as `{page}.{n}`); a number typed into a wire's properties is kept.
  *One number per wire* gives every wire between two connection points its own
  number instead, e.g. for pre-cut wires.

## 5. Parts

- *Devices › Parts management* opens the parts database (product groups, filter,
  part editor with commercial, technical and typed mounting data, function templates,
  connection points, 2D / 3D models, assemblies). Parts are imported from CSV,
  BMEcat, EPLAN parts XML, EDZ files of the EPLAN Data Portal (*File › Import*) or the
  data portal (*Master data › Data portal*).
- Assign parts in the *Parts* tab of a device's properties (*Add part…*); the device
  selection offers only parts that provide the device's main function. *Apply
  designations* takes the connection point designations from the part. The *Devices*
  section of the Insert center places a new device from a part with functions.
- A part can also be dragged from the tree of *Parts management* or from the results
  of the *Data portal* onto a schematic page: the symbol of its main function is placed
  there as a new device with the part assigned. A part that is not in the parts
  database yet is imported first (from the example catalog, or downloaded from the
  parts server). The command line does the same with `place_part`.
- The *Unplaced* navigator then lists the functions of the assigned parts that are not
  in the schematic yet (for example the reserve contacts of a contactor); drag one
  into the page to place it with its tag and designations.

## 6. Terminals and plugs

- Terminals are placed like other symbols (*Terminals* library); terminals with the
  same tag form a strip. *Devices › Terminal strips* orders them, adds spares,
  jumpers (plug-in, saddle, wire), end brackets and plates and multi-level blocks.
- The *Strips / plugs* navigator shows each strip in rail order and each plug with its
  pins; a click shows a placed terminal or pin, spares and unused pins are dragged
  into the page.
- *Connections › Cables* defines cables; select wires and use *Assign to cable*, or
  draw a cable definition line across them (*Insert › Cable definition*).

## 7. PLC

- PLC inputs and outputs are placed from the *PLC* library with their card tag and
  address. *Devices › PLC hardware and bus topology* adds stations, racks and modules
  from device descriptions (GSDML, ESI); *Devices › PLC overview* lists all points
  with their connected devices and readdresses cards.
- The *PLC* navigator shows the cards with their channels; free channels of cards with
  a device description are dragged into the page.
- *File › Export* writes the symbol table for the PLC programming tool: TIA Portal,
  Studio 5000, STEP 7 classic, TwinCAT 3, Control Expert, GX Works or IEC 61131-3.

## 8. The project check

- The *Messages* pane below the page runs the checks continuously (devices,
  connections, terminals, cables, PLC, panel layout, …) and lists the messages as a
  table; a click on a column sorts, a click on a message jumps to its place (F4 shows
  the pane).
- Right click a message to accept it as checked, to change the level of its kind or to
  switch its check off; *Project data › Check settings* lists them and exchanges check
  schemes with other projects.

## 9. Reports

- *Project data › Reports* shows every report (device list, bill of materials, terminal
  diagram, cable diagram, plug diagram, PLC assignment, connection list, …) as a
  table with export to CSV and Excel.
- *Insert as report page* (or *Home › New page › New report page*) inserts a report as
  pages of the project; they update when the project changes. *Master data › Forms*
  chooses the columns of a report form or switches the terminal, cable and plug
  diagrams and the PLC assignment to their graphical form.
- The bill of materials sums all parts of the devices, terminals, cables, harnesses,
  panel layout material, ferrules and marker material; assemblies list their
  components. Its form in *Master data › Forms* also offers the data of the parts as
  columns (identifying letter, order number, supplier, weight, …): a form that ticks
  one shows it, the standard form keeps the columns of the report.
- *Project data › Edit in table* changes devices, connections, terminals, cables, plug
  pins, PLC points, pages and parts in bulk (filter, fill, find and replace, CSV); the
  navigators open it for their rows.

## 10. Panel layout

- The *Panel layout* workspace (*View › Workspaces* or the chooser in the quick access
  row) shows the *Layout space* tab of the ribbon: enclosures, mounting plates, rails,
  ducts, busbars, cutouts and the devices of the schematic; the 3D view shows the
  enclosure with the door, routed wires and duct fill.
- The *Wiring* workspace is the wiring assistant for the workshop (wires in order with
  colour, cross-section, length and end treatment); the *Mounting* workspace is the
  mounting assistant (items in mounting order with place, size and part). *Wiring ›
  Tablet mode* enlarges texts and buttons for a touch screen.
- Drilling patterns (*Layout space › NC data*), and the panel layout in 3D (STEP, glTF,
  JT, IFC, SolidCraft, *File › Export*) are exported for production.

## 11. Output

- *File › Export* lists all exports: PDF (all pages or a page selection such as
  `1-3, 5`, with bookmarks and clickable cross references), HTML for printing, DXF /
  DWG, SVG, the production wire list, marking (with labeling schemes for marking
  programs), harness KBL and nailboard drawings, PLC tables, AutomationML and 3D
  formats. Exports with options ask for them first.
- Every device tag of the bill of materials and of the device list leads to the main
  function of its device: in the PDF to its place on the page, in the editor with
  Ctrl + click or a double-click on the tag to its page. A row of the device list whose
  device has no main function leads to its page as a whole, as before.
- *File › Print* opens the print dialog of the system with all pages or the current
  page; its page range chooses what is printed. Each page is fitted to the paper and
  turned where it is larger so. In the browser, and on a Linux desktop without the
  print portal, the browser's print dialog opens instead.
- *Project data › Export as PDF in language* writes the PDF in one of the project
  languages (*Project data › Project languages*).

## 12. Changes and review

- *Project data › Revisions* creates revisions; changes since the last released
  revision are marked on the pages and listed with old and new values in the revision
  overview. Released pages are locked.
- The *Review* workspace and *Insert › Comment* / *Markup* hold comments and redline /
  greenline markup; *Import PDF comments…* takes the comments a reviewer made in a
  PDF export.

## 13. Automation

Everything above is also available without the user interface: the command line
(`cargo run -p openecraft-cli -- help`) and the MCP server for AI agents
(`openecraft-cli mcp`) offer the same commands, checks, reports and exports, and
plugins add their own (see [plugins.md](plugins.md)); in the editor they are in
*Plugins › Plugin commands*, where the star pins a command to the *Plugins* tab;
*Move up* / *Move down* beside a favorite set the order of the *Plugins* tab.
