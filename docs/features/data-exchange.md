# Output and data exchange

PDF, DXF / DWG, SVG and 3D exports, DXF / DWG import, the enterprise integration layer (ERP, PDM, PLM, ECAD, MCAD, procurement, wiring machines), the exchange with KiCad and FreeCAD, projects of Elektroplanung, and Autodesk Vault.

## Output / data exchange

**PDF** of all pages or a page selection (`1-3, 5`;
also for the HTML print document; *File › Print* offers all or the current page in the
print dialog of the system, in the browser in its print dialog) with bookmarks per page, clickable cross
references and report rows (links to pages left out are dropped); texts beyond Latin-1 such as Polish, Czech, Turkish,
Greek or Cyrillic are written with an embedded subset of the Ubuntu font, searchable
and copyable, **DXF** and **DWG** (AutoCAD 2004 in
millimetres, the same drawing: layers by kind, solid and dashed line types, the text
style `OEC` in Arial) per page or all pages side by side, or as sheets (export option
*Sheets*, `sheets`): a paper space layout per page, named after the page, with its
paper size, in a DXF or DWG of AutoCAD 2004; every symbol is a block reference with its device
tag, function text and connection point designations as attributes (export option
*Explode*, `explode`: single lines and texts instead), SVG per page, pages as **PNG** pictures (`png` one page, `png_zip` a file per page named after it; 100 to 10000
pixels wide, in colour, grey or black and white), printable HTML, production wire list (CSV with wire numbers,
ends, colour, cross-section, routed length, stripping length and termination of
both ends (ferrule per DIN 46228-4, twin ferrule, ring, fork, pin, flat plug or
receptacle terminal) with their parts, a twin ferrule named with the other wire and
listed at the first of them, cable cores; panel wires sorted by
cross-section, colour and length for wire processing machines; ferrules and terminals
also in the BOM; with a UTF-8 byte order mark, as
the report CSVs of the editor, so that spreadsheets show `mm²` and umlauts), report CSVs, PLC symbol tables,
NC data of mounting plates, the **panel layout in 3D** as **glTF 2.0** (viewers, web,
PLM; metres, one node per enclosure and item, colours), **STEP AP214** (MCAD;
faceted solids with colours, millimetres, z up), **IGES 5.3** (MCAD; B-rep solids
with planar faces, open shells for non-closed meshes, colours and names), **IFC4**
(BIM; a distribution board per enclosure with its components as triangulated
elements), **JT** (PLM viewers; tri-strip meshes per item, JT 8.1 layout),
**Parasolid XT** (MCAD such as SolidWorks, NX, Solid Edge, Onshape; transmit text of
schema V13 in metres, every closed part a faceted solid body whose coplanar
triangles are merged into planar faces, open meshes a sheet body) and **SolidCraft**
(`.sc`, the designs of the parametric CAD SolidCraft; a component per enclosure with
a mesh body per item, colours, millimetres, z up) –
walls, door, mounting plate, rails, ducts, busbars and devices with the 3D models of
their parts.
**DXF / DWG import** (*File › Import › Import DXF / DWG as page…*): old drawings as graphics
on a new schematic page – lines, polylines, circles, arcs, ellipses, splines, texts,
MTEXT, block references and dimensions, in their units, scaled down to the drawing
area when they are larger. Circles, arcs and full ellipses stay such shapes, a
polyline one polyline (its bulges arcs), splines and parts of ellipses polylines along
the curve; the layers of the drawing become layers of the project with their state
(off or frozen: hidden, locked, not plotted) and colour, layer 0 the default layer;
elements on layer 0 of a block take the layer of the block reference, and a layer of
the project of the same name in another case takes its elements. A drawing exported by
OpenECraft brings its elements back to the layers of the project they came from. DWG files of AutoCAD R12 … 2018 are read (and written)
with the pure Rust [acadrust](https://crates.io/crates/acadrust) crate, also in the
browser. EDZ files of the EPLAN Data Portal are read as parts (see [parts management](parts.md)); their 2D window macros become symbols and their 3D macros the 3D
models of the parts.

**Reference drawings** (*Insert › Reference drawing…*; the section *Reference drawings*
of the *Page properties* and, for a level, of the tab *Floor plan on paper* of the
*Buildings* pane): the DXF or DWG of another trade – the architect's floor plan, the
HVAC layout – lies faintly under a page or a level without becoming part of it. It is
linked to its file (relative to the project folder where the file lies in it or beside
it) and kept as an embedded copy, so the project opens anywhere. Its origin lies at a
point of the page and its millimetres are divided by the page's scale: the first one on
a page without a scale gives the page a standard scale it fits into, the next ones take
the placement of the first, so all share their coordinates. Under a level the drawing
lies in the millimetres of the building from its origin and is drawn on the
installation plans of the level and in its site plan. Name, origin, scale, angle and
how faint it is drawn are changed in the section, and each of its layers is shown or
hidden, printed or not. When the file changed the section says so: *Reload* reads it
again (*Insert › Reload reference drawings* all of them), the placement and the layers
switched stay; *Reload from…* reads a new revision from another file and links that
one. The DXF / DWG export of a page with the option `reference` writes the page in the
coordinates of that reference drawing, without the frame, for the other trade to take
in as an external reference; `with_reference` adds the reference drawings themselves
on layers of their own. The command line and the MCP server have
`add_reference_drawing`, `reload_reference_drawings`, `list_reference_drawings`,
`set_reference_drawing` and `delete_reference_drawing`.

## Enterprise integration

**Enterprise integration** (*Tools › Enterprise integration…*): one integration
layer with connectors for **ERP** (item master and BOM, CSV), **PDM** (project and
page metadata, JSON), **PLM** (engineering BOM, JSON), **ECAD** (components and
netlist for PCB design, JSON), **MCAD** (device placement, CSV), **procurement**
(order list per supplier, stock and pack sizes considered, CSV) and **wiring
machines** (job list with cut length, stripping and ferrules, CSV). All connectors
work in both directions and share one neutral field vocabulary: exports use the
field codes as columns / keys, imports recognise the codes, common English and
German column names (`Material`, `Bestand`, `refdes` …) and the column mapping of a
*profile* (e.g. `MATNR` → `erp_number` for SAP). Imports are shown as a list of
changes that are reviewed and taken over: ERP numbers, prices, stock and lead
times, PLM item IDs, revisions and lifecycle states (obsolete parts in use are
flagged by the check), PDM document numbers and states, part assignments from the
ECAD system, device positions from the MCAD system, order confirmations, and the
wire processing feedback as wiring marks. Each export stores the exported values,
so values changed on both sides since are reported as conflicts and values the
other system left unchanged never overwrite local edits. A neutral exchange file
(`openecraft.exchange/1`, JSON) holds everything for systems without a connector;
the exchange log is kept in the project. Devices, their places in the panel layout and
pages carry the GUID of the object (`guid`), so an import finds a device or page that
was renamed since the export by it.

## KiCad and FreeCAD

OpenECraft exchanges data with the free tools for PCB design, [KiCad](https://www.kicad.org),
and for mechanical design, [FreeCAD](https://www.freecad.org), in their own file formats.

| What | Direction | How |
| --- | --- | --- |
| A board as a device | KiCad → OpenECraft | *File › Import › Import KiCad board as device…* reads the netlist of the board (`.net`) |
| A circuit for a board | OpenECraft → KiCad | *File › Export*, *KiCad netlist*; in KiCad's PCB editor *File › Import › Netlist* |
| Symbols | both | *File › Export*, *KiCad symbol library*; *Import symbol library…* reads `.kicad_sym` |
| Part numbers and descriptions | KiCad → OpenECraft | connector *KiCad* of the enterprise integration: a netlist or a bill of materials (CSV) |
| The panel layout in 3D | OpenECraft → FreeCAD | *File › Export*, *Panel layout in 3D for FreeCAD*: a macro that builds the layout |
| Positions of the devices | FreeCAD → OpenECraft | connector *FreeCAD* of the enterprise integration: the document saved in FreeCAD (`.FCStd`) |
| 3D models of parts and boards | KiCad, FreeCAD → OpenECraft | STEP files as the 3D model of a part |
| Drawings | both | DXF |

**A board designed in KiCad as a device.** Write the netlist in KiCad's schematic
editor (*File › Export › Netlist…*, format KiCad, or `kicad-cli sch export netlist`).
*Import KiCad board as device…* adds a schematic page with a device box for the board
and a device connection point for every pin of its connectors (`J1.1`, `J1.2` …), the
net of the board written at each pin (`+24V`, `IN1`). The board is then wired like any
other device and appears in the connection lists, cable plans and the bill of
materials. Connectors are the components with the references J, P, X, CN, CON, TB or
XS and those of KiCad's libraries *Connector* and *TerminalBlock*, without test
points (TP) and jumpers (JP); a board with many
pins goes on to further boxes and pages. The board gets a part (`PCB.<name>`) with
the title, company and revision of the title block and the list of its components.
The tool `import_kicad` of the command line and the MCP server also takes the board
file (`.kicad_pcb`), whose outline on the layer `Edge.Cuts` gives the size of the
part, the device tag and the components whose pins are the connections. The 3D model
of the board is the STEP file KiCad writes (*File › Export › STEP*,
`kicad-cli pcb export step`), assigned to the part like every model.

**The circuit as a KiCad netlist.** Every device with electrical connections is a
component (reference: the device tag, value: the type number of its part, fields
*Part number*, *Manufacturer* and *Order number*), every potential a net of
connection points. Footprints are assigned in KiCad; their pads are named like the
connection points (`A1`, `13`). The components keep their identity from export to
export, so the PCB editor updates a layout instead of starting again. A netlist or a
bill of materials (CSV with the column *Reference*) that comes back from KiCad
assigns part numbers and descriptions through the connector *KiCad*, as a list of
changes to review.

**Symbols.** The export writes the symbols placed in the project and its user symbols
(with the parameter `all` the whole library) as a KiCad symbol library: 4 mm here are
2.54 mm (100 mil) there, so the connection points lie on KiCad's grid. A `.kicad_sym`
file is read as user symbols in a library named after the file, 1.27 mm (50 mil)
there as 4 mm here: a symbol per unit
(`LM358 A`, `LM358 B`), the pin names inside, derived symbols with the graphics of
their parent, power symbols as potentials. Reading a library again replaces its
symbols.

**The panel layout in FreeCAD.** The export is a macro: run it in FreeCAD (*Macro ›
Macros…*) and it builds a document with a part container per enclosure and an object
per component, rail, duct and device, named with the device tags, as solids (objects
with very many triangles stay meshes; two settings at the top of the macro decide).
Every device carries its tag, part number, enclosure, mounting face and place as
properties of the group *OpenECraft*. Move devices in FreeCAD, save the document and
read the `.FCStd` file with the connector *FreeCAD*: the positions come back as a
list of changes, with the conflict detection of every connector. Models designed in
FreeCAD are assigned to parts as STEP files.

```bash
openecraft-cli -p plant.oec import_kicad --path relay-io.net --board relay-io.kicad_pcb
openecraft-cli -p plant.oec import_kicad --path Device.kicad_sym
openecraft-cli -p plant.oec export --format kicad_netlist --path plant.net
openecraft-cli -p plant.oec export --format kicad_symbols --path plant.kicad_sym
openecraft-cli -p plant.oec integration_export --connector freecad --path plant.FCMacro
openecraft-cli -p plant.oec integration_import --connector freecad --path plant.FCStd --apply
```

## Projects of Elektroplanung

Projects of the freeware program *Elektroplanung* (`.epr`) are opened as a project of
their own: *File › Import › Import project of another program…*, *File › Open*, or
`import_project` on the command line. Nothing of the old program is needed: the file
holds its symbols, and each one in use becomes a project symbol with its drawing and
connection points (library *Elektroplanung*), in the variant and with the options of
the placed symbol.

| In the file | In the project |
| --- | --- |
| Plant | function (`=`) of its pages; a single plant without a designation needs none |
| Schematic sheet | schematic page (A4, as many columns as the plant has current paths) with its location (`+`) |
| Cover sheet, table of contents, cross references, terminal diagram, fuse overview, parts list | cover page and report pages, filled in by OpenECraft: the cross references as the device list, the fuse overview as the report *Distribution board overview* |
| Title block | title block of the pages with the same lines, texts and placeholders; created, changed, creator, drawing number, owner and customer are properties of the project and its pages |
| Placed symbol | project symbol with tag, function text, value (*Technical characteristics*) and part |
| Contact with the tag of a coil or of another device | auxiliary function of that device, listed in its contact mirror |
| Wire, busbar | wires; a busbar names its potential |
| Terminal | terminal of its strip; terminals with the same number become the levels of one terminal |
| Reference to another sheet | interruption point where a wire or busbar ends on it, with the same name as the reference of the other sheet that points back; else a note |
| Line, rectangle, circle, curve, text, table, picture | graphics, texts and images of the page |

Wires are joined where the file names a connection, not where they happen to touch:
the pages are set to *Require explicit wire junctions*. The file does not say which
reference of the other sheet continues a wire: two references are joined when their
texts name each other's current path (`2.1` and `1.8`), else in their order from the top.
A sheet whose drawing is larger than the drawing area of its page is scaled down when
the import is told to (*Scale sheets … down to fit* in the dialog of the import, `fit=true`
on the command line). The dialog says how many sheets do not fit and names each of them
with how far its drawing reaches over the drawing area, in percent of the area;
`import_project --inspect` says the same on the command line without importing. The
texts of the title block lie in the middle of their fields, as large as the field
allows. After the import a message lists what the file holds and the
project does not, such as references that were joined by their order or found no other
end. The file format is described in `docs/epr-format.md` of the repository.

**Floor plans as rooms** (*Build the floor plans … in the layout* in the dialog of the
import, `rooms=true` on the command line): a sheet without wires whose drawing closes
named rooms in with devices in them becomes a level of a building in the layout, one
building per plant with the sheets as its levels from the lowest up. Lines and
rectangles are the walls, a text inside names the room, a curve at a wall is the swing of
a door, and two ends of walls that face each other are an opening. The symbols of the
sheet hang in their rooms as parts of the room installation with their tags – socket
outlets, switches and thermostats on the nearest wall, ceiling lights and smoke alarms
on the ceiling; a symbol without a part of its kind stands there as a device connection
box. The page of the sheet becomes the installation plan page of its level. It is drawn
from the rooms, so a wall, door or device moved in the layout moves on the page too, and
one dragged on the page moves in the layout. The scale is what a text of the sheet names (`M 1:50`), else
1 : 50, or `plan_scale`. Slanted walls get corners at right angles, and what the sheet
draws beside its rooms (legends, notes) is not imported. A door or a wall drawn up to a
millimetre beside the wall it belongs to is put onto it. The dialog of the import says
how many sheets are floor plans and how many rooms, doors and devices each holds.

## Projects of an EPLAN export

A project export of EPLAN (`.epj`, the PXF format, root type `Project`) is opened as a
project of its own through the same commands as above (*File › Import › Import project
of another program…*, also *File › Open* in the editor, and `import_project` on the command line). The file is not loaded as a tree: the pages and
the symbol definitions they need are read from its text, so exports of hundreds of
megabytes are possible. This first step brings the pages of the drawing; one way only. The
parts the project uses are imported too, with their data and their function templates, and
each device gets the parts its functions name. A function of the terminal category is a
terminal of its strip, labelled with the designation the export gives it there, so the
strip keeps its terminals in the order of their designations; the cable definition lines
become cables, while potentials follow in a later step.

| In the export | In the project |
| --- | --- |
| Schematic page (multi-line) | schematic page in the order of the export, with its number (`3`, sub-page `3.a`) and description; a number another page has already gets `_2`, `_3` … |
| Form and drawing scale of a page | the sheet of the page: the size of its form times its scale, as a built-in or a custom plot frame; a page without a form gets the smallest standard sheet from A3 up that holds its content |
| Function placement | a symbol of its own, drawn with the symbol the export defines, tagged by the designation of its device (`-K11`), with the `=` and `+` texts of the structure box its place lies in, if any (`=A+B-K11`); the same tag on two pages is one device, its first function the main function and the others auxiliary functions; a function without a numbered designation has no tag |
| Lines, polygons, circles and texts drawn on the page | lines, polygons, circles and texts of the page |
| Cable definition line (a `SPECIAL/4` function with a line across wires) | a cable definition: the wires it crosses become the cores of its cable, which its designation names (`-W1`) and which takes the `=` and `+` texts of the structure box its line lies in; a line without a length stays a connection marker; a cable drawn on a further page keeps the cores of the first one and gets one for every wire it has left; a connection definition point where the line crosses a wire names the core by its number or colour; the cable takes its part and cross-section from the line and its spare cores from the part |
| Object ID of a page, a placed function or a cable definition line (`A1`) | a foreign key of the system `eplan` |
| Overview, cable overview, panel layout and model view pages | left out: the export holds no drawing for the overview pages, they are generated from the project; the panel layout follows in a later step |

The wires of a page are the automatic connections between connection points that meet;
the wires and wire numbers of the export are not read. The import says what it left out:
the pages of each kind and those it could not read (one broken page does not stop the import), the
placements whose symbol it cannot draw, connection markers, placeholders and transfers,
and the records it did not understand. Potentials are not imported yet.

The numbers in front of the page number of a page identifier (`1 2:5`) are not structure
texts, and the export holds no link from them to the texts, so the structure of the pages
is not imported: pages keep their numbers and devices their plain tags. Only a device or a
cable in a structure box of the page takes the box's `=` and `+` texts. A tag under two different
structure numbers cannot be told apart: the first keeps it, the later ones are left without
a tag, and the import counts them. A cable among them is not imported at all. Wires are not drawn across an autoconnect break point of
the export.

## Autodesk Vault

OpenECraft connects to Autodesk Vault Professional 2025.2 or newer through the Vault
Data API (REST, `/AutodeskDM/Services/api/vault/v2`), so projects, documents and 3D
models are exchanged with the PDM system directly instead of through files.

- In the editor: *Tools › Autodesk Vault…* – enter the server address, the knowledge
  vault, user name and password (or the access token of a Vault session or an Autodesk
  account) and *Sign in*. Browse the folders and search the file properties below the
  folder shown.
- **Import**: a selected file is opened as the project (`.oec`, `.oecz`), imported into
  the parts database (CSV, JSON, BMEcat, EPLAN XML, EDZ, enclosure packages as ZIP), assigned as 2D / 3D model of a
  part (SVG, STEP, IGES, Parasolid, JT, SolidCraft, IFC, STL, OBJ – e.g. models of the mechanical design kept
  in the vault), inserted as a page (DXF, DWG) or as a document page (PDF, Office files,
  images), read with a connector of the enterprise integration layer, or saved as a
  local file. The file name suggests the use.
- **Export**: the project file, every export of *File › Export* (PDF, DXF / DWG, the
  panel layout in 3D as STEP, IGES, Parasolid, JT, SolidCraft, glTF or IFC, reports, PLC tables, exports of
  plugins) and the connector exports go into the folder shown. A file of the same name
  there gets a new version (checked out, uploaded in parts, checked in with the
  comment; the checkout is undone when something fails), otherwise the file is added.
  A project opened from the vault is checked in again with *File › Save (Check in … to Vault)*.
- **Items**: *Update part links from Vault items* finds the Vault item of every project
  part (by item number or by its *Part Number* property) and shows the item numbers,
  revisions and lifecycle states as changes of the PLM connector for review, with the
  same conflict detection as file imports.
- Command line / MCP: `vault_connect`, `vault_browse`, `vault_items`, `vault_download`,
  `vault_open`, `vault_upload`, `vault_sync_items`. An MCP session signs in once with
  `vault_connect`; the command line starts a session per call and takes server, token
  and vault id from `OPENECRAFT_VAULT_URL`, `OPENECRAFT_VAULT_TOKEN` and
  `OPENECRAFT_VAULT_ID` (`vault_connect` shows the token and vault id of a sign-in).

```bash
openecraft-cli vault_connect --url https://vault.example.com --user anna --password …
export OPENECRAFT_VAULT_URL=https://vault.example.com OPENECRAFT_VAULT_TOKEN=V:… OPENECRAFT_VAULT_ID=101
openecraft-cli vault_browse --query "Plant 1"
openecraft-cli -p plant.oec vault_upload --folder 42 --format step --comment "Panel layout"
```

- Passwords are not stored and the token is kept in memory only. The browser version
  needs a Vault server (or a reverse proxy in front of it) that allows cross-origin
  requests from the editor's address.
