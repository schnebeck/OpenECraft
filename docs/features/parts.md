# Parts management

The parts database shared by all projects (EPLAN style): commercial, technical and
mounting data, function templates, connection points, 2D / 3D graphics and the import of
manufacturer data. Parts are shared between installations through the
[parts server](../parts-server.md).

## Parts database

A global **parts database** shared by all projects (product top group / group /
subgroup tree, filter), with general, commercial (price, price unit, packaging, quantity
unit), technical, mounting (dimensions, weight) data, accessories and a **function
template** per part (e.g. coil A1/A2, main contacts, 13/14 NO). The database is kept
in a **parts folder**: a file for each part, its picture and 3D model beside it (the
folder `parts/default/` of the app's data on the desktop, a folder of the private file
system in the browser). *Settings › Parts database* lists the parts folders: one is
active, another (a git checkout, a share) can be added and switched to. *Reset parts
database…* starts a new empty folder and keeps the one before. The first start of a
version with parts folders moves the database an earlier version kept there. A parts
folder opens from its search index (`.cache/parts-index.json`, rebuilt from the part
files when it is missing): a part file is read when the part is shown, edited or
used, so a large database opens quickly.

- **Accessories** that only work with other parts (auxiliary and signal contacts,
  contact blocks, tab *Accessories*): a part lists its accessories, an accessory can
  name the parts it fits (*Fits these parts*) – either side makes the pair, so one
  accessory serves many parts and a manufacturer's data can add one without changing
  its main parts (the Hager CZ001 signal contact names the RCCB CCA216D, the CDA440D
  names the CZ001). An accessory is flagged as such and says where it is mounted: on
  the front (stacked in depth), on the left or right side (beside the part on the rail),
  under the part as the base it stands on (the univers N component module under the
  Hager LT153 NH1 fuse switch disconnector: the device takes the module's footprint,
  the part sits centred in front of it), built into the part (the undervoltage release
  and the auxiliary switch in the slots of the h3+ circuit breaker HNT161GR: no room of
  their own, their terminals are on the breaker, and their coils drawn beside the
  breaker are functions of the accessory, not a second main function) or not at all.
  Several of one base part lie side by side along the longer side of the part (the
  Hager LVZW150 current transformers clipped in behind the three poles of an LVSG NH
  fuse switch disconnector strip), different base parts on each other. In a project the device's *Parts* tab offers the accessories that fit
  its parts (*Add accessory*) and shows the part each one sits on; its functions add to
  the device's contacts; the check `accessories` reports an accessory on a device
  without a part it fits; the panel layout and the 3D view draw it at its place with
  its own terminals, and the device gets wider or deeper. An accessory the part does
  not work without is marked *Required*: selecting the part for a device adds it, unless
  the setting `project.skip_required_accessories` is on, and the check
  `required_accessories` reports a device that lacks it. Command line / MCP:
  `list_accessories`, `add_accessory`, `add_accessories`; parts server: `GET /parts/{number}/accessories`;
  CSV columns `Accessory`, `Accessory mounting`, `Fits`, `Required accessories` (part
  numbers separated by `,`, by ` | ` when one has a comma); BMEcat
  references of the kinds `accessories` and `base_product`; EPLAN XML and EDZ
  `P_ARTICLE_ISACCESSORY` and `<accessoryposition>` (`necessary`: required; an accessory
  list gives its parts, required when it is inserted complete).
- **Links** to the manufacturer's pages and files (tab *Links*): the datasheet and a
  list of links, each with its kind (product page, datasheet, manual, certificate,
  drawing, 3D model, EPLAN data (EDZ), device description (GSD, ESI), download page)
  and an optional name. The files stay on the manufacturer's site, so they are always
  current; the part details, the data portal and the parts server's web page open them
  in the browser. A catalog of the parts server has links of its own (the
  manufacturer's download pages). The bundled catalogs give their parts the
  manufacturer's product page. CSV column `Links` (`Kind address [name]`, ` | ` between
  them); BMEcat documents with a web address and the EPLAN external documents
  (`P_ARTICLE_EXTERNAL_DOCUMENT_1` …) are read and written as links.
- **Assemblies**: a part can consist of component parts with quantities (tab
  *Accessories*, CSV column `Components`: `NUM:2|NUM2`); the bill of materials lists
  them under the assembly (nested assemblies resolved at any depth, priced as included).
  It takes the parts of the devices from the bill of parts, one row per part reference
  with its device by id and the components of an assembly below it; the check
  `assembly_cycle` reports a part that contains itself through its assemblies. EPLAN XML
  and EDZ files give the components from `<assemblyposition>` and `<moduleposition>`
  (`count`); the EPLAN XML export writes them as `<assemblyposition>`.
- **Variants**: a part can be a variant of another (*Variant of* on the tab *Data portal*,
  `variant_of` in the part data, with the *Variant ID* `variant`). The file of the base part
  holds all its variants, each with its ID, its part number and only the fields that differ;
  a field a variant has empty or at zero where its base has a value is one of them. In the
  tree, the search and on the parts server every variant is a whole part under its own
  number. When the base changes, the fields that were the same in the variant follow it.
  A variant whose base is in another parts folder, or is deleted, is a whole part file of
  its own. A part that names a base without a variant ID (older files, a CSV file without the
  column `Variant`) takes the fields it leaves empty from its base; in the parts database it
  becomes a whole variant when it is opened, and the next change of it puts it into the file
  of the base. The check `variant_cycle` reports such a part that is a variant of itself.
  CSV columns `Variant of` and `Variant`. In EPLAN XML and
  EDZ files each variant of a part (`<variant>`) becomes a whole part of its own, not a
  part variant: variant 1 (or the first, when none is 1) keeps the part number, a further
  one without a part number of its own is numbered `<part number>-V<P_ARTICLE_VARIANT>`
  (`-V2`, `-V3`, …), and one with its own `P_ARTICLE_PARTNR` keeps that.
  The EPLAN XML export writes every part as a `<part>` of its own, a part variant whole,
  with its accessory positions, so that imported parts read back as they were.
- **Typed mounting data** per part (tab *Mounting*): clearances (top, bottom, left,
  right, front, EMC, service space), mounting holes with thread, door, front and face cutouts
  (several per part, each round or rectangular with its centre from the middle of the
  front view, a turn and a corner radius: table and preview in the tab, text form
  `197 x 141 @ 0/-6.5 R3 15°; Ø16 @ 80/60`), power loss, how far an accessory sticks out, fastening, faces, collision class and
  terminal type. They drive the panel checks, drilling, cutouts and the climate
  calculation; CSV has a column per value (`Power loss`, `Mounting holes`, …). Older
  parts with these values as `Key: value` lines in the technical data still work;
  imports and the built-in catalog move such lines into the typed fields, the part
  editor offers it for existing parts.
- **Connection points** per part (designation, position in the front view, the
  direction the wire leaves); parts without their own get them from the function
  templates by the IEC convention (odd designations at the top, even at the bottom, door
  devices from the rear, PLC modules at the bottom, surge arresters with the earth and
  the remote signalling contact at the bottom). The devices of the bundled catalogs
  that are not wired this way (Victron, Pylontech, Beckhoff, Phoenix Contact power
  supplies) and the 19-inch devices (power inlet at the rear) have their own; generated
  models draw their terminals at the connection points. Edited in the part editor (tab
  *Connection points*: table, click into the front view to place one); the panel layout
  wires to them; CSV column `Connection points`: `A1:22.5/0/55/up|A2:…`.

## Graphics and 3D models

2D front view (SVG) and 3D model per part:

- **STL**, **OBJ**;
- **STEP**: solids and surface models of AP203 / AP214 / AP242 files, including
  elliptical and polyline edges, with their surface colours, placed by their
  assembly structure (also where a part's solids hang on a further representation, as
  in the CAD models of CADENAS such as Rittal's), tessellated and converted to mm;
- **IGES 5.3**: solids and trimmed surfaces;
- **Parasolid** (`.x_t` / `.x_b`): bodies of V13 and newer transmit files, planes,
  cylinders, cones, spheres, tori and B-surfaces tessellated exactly, blends and other
  procedural faces filled from their boundary;
- **IFC**: tessellated, faceted and extruded bodies of all products, placed and
  converted to mm;
- **JT**: the tri-strip meshes of JT 8 files;
- **SolidCraft** (`.sc`): the bodies of the model SolidCraft keeps with a design, placed
  by its components; planes and the NURBS form of curved faces tessellated exactly, mesh
  bodies as they are. A design saved without its model cache is read only when it holds
  mesh bodies alone.

The model of an enclosure's mounting plate, a separate file such as the `CAD_MPL_…` file
of Rittal's CAD models, is read with *Import its model…* under *Mounting plate*: its
width and height become the part data `Mounting size: 699 x 1896`, and an enclosure of
the part gets a plate of that size, centred unless the part names its `Mounting origin`.

Parts with dimensions but without a model get a generated one by what they are: DIN
rail devices with their terminals, toggle or display, terminals in their colours (PE
green, N blue), PLC modules, fuse switch disconnectors, wall-mounted electronics with
display, cable glands (hexagon body, neck and dome, in nickel-plated brass or polyamide
by their material and colour), 19-inch devices and rack batteries, PV modules, pumps, motors,
vessels, heat pumps, compressors, refrigeration dryers, valves with lever or actuator,
pipe fittings, manifolds and air treatment units. Devices of the bundled catalogs
are drawn after their product photos: Victron inverters with their black corner caps
and orange band, the Cerbo GX and SmartShunt, the Lynx distributor, Pylontech rack
batteries with handles and terminals, Hager fuse switch disconnectors, meters and
modular devices, DEHN arresters with their plug-in modules, Beckhoff EtherCAT
terminals, Phoenix Contact power supplies, Siemens motor protection switches and
contactors. Generated models are painted (a colour
per triangle, `colors` of the mesh), and so are STEP models with surface colours;
other imported ones take the colour the 3D view gives the device. Floor-standing parts stand upright on the floor of a room.

## Parts in the project

- **Project parts**: parts are copied into the project when assigned; synchronize
  project ← database, transfer project → database, remove unused project parts.
- **Part selection** dialog with *device selection* (only parts providing the device's
  main function); several parts per device with quantity (contactor + aux block).
- **Replacing a part:** *Part selection…* in the context menu of a device replaces its
  main part, *Replace part…* beside a part in the Parts tab of the properties that part;
  a list in the dialog switches between replacing a part and adding one. The new part
  keeps the place, the quantity and the functions bound to the old one; the connection
  point designations stay (*Apply designations* takes those of the new part). On the
  command line / MCP: `replace_part`.
- Function templates drive **reserve contacts** in the contact image, "Apply
  designations" (connection point numbers from the part) and the project check (more
  functions placed than the parts provide, parts missing in the project).
- **Device selection on the command line / MCP:** `select_part` makes a part the main
  part of a device and pairs its function templates with the placed functions: a
  function keeps the template of its connection point designations, the others take
  the next template of their kind and its designations. It lists the templates left
  open (spare functions to place) and the functions no template provides. A part's
  accessories and the parts of an assembly come into the project with it. Functions whose
  own designations it replaces are listed with the designations they had. A function keeps
  the template it was paired with; `open_templates`, `unpaired_functions` and
  `place_open_template` list the open templates and the functions without one and place a
  function from an open template.
- **Part numbers that differ only in case** (`SIE.3RT2015` and `Sie.3rt2015`): the check
  `part_number_case` warns about them.

## Import and export

- **CSV** (`;` separated, header names) and **JSON**, import and export.
- **BMEcat** catalogs (1.2 / 2005, as published by manufacturers and wholesalers, e.g.
  from the EPLAN Data Portal or ETIM / eCl@ss data pools): identification, description,
  price, data sheet, the ETIM / eCl@ss class and every feature as technical data;
  dimensions, weight, rated current / voltage and power loss go into their fields (by
  feature name, or the ETIM codes of width, height and depth).
- **EPLAN parts XML**: the parts management export of EPLAN (`<part>` with
  `P_ARTICLE_*` attributes and variants, multi-language texts, product groups by their
  exchange numbers) is imported like the other formats, and parts export as EPLAN parts
  XML for the way back (parts management, `parts_export --format eplan_xml`). Function
  templates become function templates (PLC inputs and outputs as PLC functions),
  connection point definitions connection points (connection points on plugs as
  `X10.1`) with the wires their clamps take (smallest and largest cross-section in mm²,
  converted from AWG where only that is given, and the most wires), drilling patterns
  mounting holes: through holes (`Ø3.3`) or tapped ones (`M4`), while a rectangular
  position or a hole larger than a screw is a cutout of the part, with its place and
  turn (an HMI panel's `197 x 141`, 6.5 mm above the middle of its front); the drilling
  records are kept with the part as they are (their subtype and third dimension are not
  interpreted yet). Of the further drilling patterns a part lists (each with its own
  offset), the first of cutouts only is the part's **front cutout**, the opening in the
  door in front of it on the mounting plate (the front of a circuit breaker); the others
  (rear connection, turned by 90°, further cutouts) are kept with the part's mounting
  data as its other drilling patterns, which a placed device can be fitted with.
  EPLAN's rail data (snap height, centre offset) or a text naming the rail
  (*DIN rail*, *Hutschiene*, *TS 35*, *TS 15*, *35 x 15*, *G 32*) make the part one for
  a mounting rail of that size (*Mounting rail 35 mm*).
- **EDZ** (EPLAN Data Portal archives, 7-Zip or ZIP as ABB publishes them): the parts XML inside is read as above,
  together with clearances, power loss and the datasheet link. Embedded 2D window
  macros become project symbols. A macro is recognised by its content, whatever its
  extension (`.ema`, or `.ems` as EPLAN 2025 saves those of the Data Portal); a macro
  file of the part that is not a window macro this version reads is reported as such. The product picture is kept with the part as a small
  JPEG (at most 192 px) and shown in the part details with its mounting data
  (mounting, holes, cutout, clearances) and the wires its connection points take.
  A 3D macro of the part (EPLAN Pro Panel, `…_3D.ema`, `P_ARTICLE_MACRO`) gives it
  its 3D model when it has none, also for the parts XML of an unpacked EDZ file or a
  vendor folder; a macro whose bodies are in a form this version does not read, or
  one that is not found, is reported in the part's EPLAN diagnostics.
  Parts Manager and `parts_import` also store the original files as attachments. The
  project and server part records carry the converted definitions and diagnostics.
  The part XML of an unpacked EDZ file (`items/partxml/…part.xml`) is read the same
  way: with the connection point and drilling pattern files next to it and the macros
  and pictures below `items/`.
- **Enclosure packages** (ZIP archives of enclosure configurators such as the Rittal
  configurator): the bill of materials (`bill-of-material.csv`) gives the parts, the
  first one is the configured enclosure (manufacturer prefix and name from the EPLAN
  macro, e.g. `RIT.1360000`, size from *WHD: 600x600x350 mm*, GTIN, configuration id
  and compact enclosure system in its technical data) with the further lines as its
  components. The preview of the EPLAN Pro Panel macro becomes its picture. The
  bodies of the macro (housing, door, mounting plate, gland plate, hinges and lock)
  become its 3D model, stood upright with the front towards +z; a macro without
  bodies leaves it to the STEP model, without its restricted cut-out and placing areas
  (Parts Manager and the editor; `parts_import` only attaches the STEP file). The
  front of the mounting plate (or else the largest surface facing the front in the rear
  half of the housing) gives the part data `Mounting origin: 25/12.5/20` and
  `Mounting size: 550 x 575`, the side of the hinge blocks beside the door
  `Door hinge: right`, so
  that an enclosure of the part gets that plate (see [panel layout](panel-layout.md)).
  The restricted areas of the macro become the part's *Restricted areas* (mounting
  data, `placing plate 0/0 550 x 20; cutout left 10/20 30 x 40`: kind, face, place and
  size in the face's coordinates), each on the face whose plane it lies in; those on
  the frame around the door are left out. The panel layout draws and checks them (see
  [panel layout](panel-layout.md#restricted-areas)). The macro, the EPLAN project
  (`.zw1`), the STEP file and the PDF documents are stored as attachments.
- **A part already known:** an EDZ file, an EPLAN parts XML or an enclosure package
  whose part is already in the parts database, on the parts server or in a catalog
  shipped with OpenECraft is merged into that part instead of replacing it (the editor,
  Parts Manager and `parts_import`). The known part is the one of the same number, else
  the one of the same order number from the same manufacturer (or the only part with
  that order number); it keeps its number, and the files and references of the import
  follow it. The import's values win; what it lacks stays, such as the part data
  `Fields`, `Rows` and `Module spaces` of the Striebel & John cabinets and panels. The
  group and subgroup stay, the technical data are merged line by line (the import's
  `Key: value` for the same key), accessories are united. CSV, JSON and BMEcat files
  still replace the parts of their numbers. Parts Manager and `parts_import` upload a
  large file in several requests; a file of it larger than the parts server takes
  (32 MB, such as some 3D macros of ABB) is not stored and named, the part keeps the
  model read from it.

### Placing an EPLAN symbol

Open **Import parts** and select the EDZ or the vendor's article XML; a dialog tells the result: for each part what it got (function templates, connection points, drilling pattern, picture, 2D front view, 3D model, the representations of its EPLAN macro) and what could not be read, and **Show in parts management** opens the part there. When the import fails, the dialog says why; **Report a bug…** then opens the bug report with what the import knows about the file filled in (also when the import left something out). On desktop, article XML can load a companion EMA from the same directory. Under **Insert center → Devices**, search for the part, select it, then select the variant before placing it. Each row has a preview and lists unresolved properties or library references. A loose EMA can also be opened using **Import symbol library**. Explicitly tagged multi-device windows can be placed as native macros.

The decoder reads PXF window macros, embedded drawing blocks, affine transforms, basic vector graphics, text, embedded pictures (up to 1 MB each) and selected property fields. Its built-in SPECIAL mappings cover PLC and device contacts 13, 17 and 20, plug and bus contact forms 34, 35 and 37, two-sided form 22 with a common designation, and overview form 40. These forms use the contact drawings in the 2007 EPLAN IEC symbol overview, pp. 1–2. The device connection points 391 and 392 of newer macros (Festo, EPLAN 2025), which that overview lacks, are single pins drawn as form 17, and the two-sided 393 has two pins as form 22. A PLC or device connection point of the IEC symbol library with one connection (the L+, M and SH points of Siemens' ET 200SP macros) is a pin at its insertion point, and a function without any connection point (the main function of a PLC box, SPECIAL 14) has nothing to connect, nor has a black box whose connection points are left open (`n`, the sensors of Festo's valves), which only draws its frame. A two-sided plug contact of that library (the sockets and pins of Festo's servo drives, designated `2:1` outside and `2:1i` inside) gets a pin for its outer side at the insertion point; its inner side, which the macro does not wire, gets none. A PLC box drawn together with its channel points becomes a complete PLC module: each point with a data type and a direction is a channel of the card, numbered per direction and signal in the order of its channel designation, so that the module appears in the PLC navigator. Physical XYZ connection points continue to belong to the panel model.

Connection symbols of a window macro become native objects: T-nodes (SPECIAL 64, 66, 67 and 72), angles (70) and double junctions (69) become T-junctions, corners and crossings, interruption points (8) the interruption point symbol with their name, turned towards the connection point in line with them, connection definition points without graphic (45) connection definition points, and structure boxes (2) structure boxes with their rectangle and aspects. The arms of a connection symbol are the directions of the connection points of its definition `user:eplan-lib:SPECIAL:NUMBER:VARIANT` (from a project export), turned with the placement; their order gives the source and the two targets of a T-junction. An angle without that definition connects as Festo's macros draw it (variants A to D: right and down, right and up, up and left, left and down); any other connection symbol without it stays an unresolved placement. A macro with such objects is a window macro, also with a single device, and inserting it draws the automatic connections between its items, so its wires appear; they belong to its macro box, so updating the box draws them again and saving it back keeps them. With *Auto-connect* on, the editor also connects the connection points still free with the rest of the page.

The importer reads local pin-slot and quoted plug/designation potential-transfer references. Reciprocal, unambiguous references between mapped static contacts on the same device create native bridges. One-way rules, missing targets, uncertain device identities and unsupported device behavior remain diagnostics. The importer keeps autoconnect breaks, cable/shield metadata, and connection definition points separately from wire segments. The source XML does not necessarily contain a routed source-to-target wire list. [EPLAN connection point logic](https://www.eplan.help/en-us/Infoportal/Content/Plattform/2022/Content/htm/xfctdefbrowsergui_d_anschlusslogik.htm)

Expand **Unresolved placements** for a part variant to view the master, source object, plug and terminal designations. For a file or a whole vendor folder, `cargo run -p openecraft-edz --example inspect -- PATH --references` streams JSON lines with native pins, outstanding references, connection controls and transfer status per representation. Coordinates on unresolved placements are insertion points. A verified native definition with key `user:eplan-lib:LIBRARY:NUMBER:VARIANT` supplies explicit pin anchors. A single-line placement with one designation per pole on each point of the definition (`1;2;3;4;5;6` for three poles on two points) gets one pin per pole on every point, in the order of its designations: `1` on the first point, `2` on the second, `3` on the first again; the designations on one point are written as `1/3/5`. Such a symbol is the single-line representation of its device: a single-line wire between two of these points stands for one conductor per pole, from the first designation of one point to the first of the other (`2`–`1`, `4`–`3`, `6`–`5`), and the check **Single-line / multi-line** reports a conductor that the schematic does not connect. Unregistered PDF artwork can be kept under `user:pdf-review:LIBRARY:NUMBER` for comparison and does not participate in mapping.

Partial variants can be inspected and placed. Missing master symbols, unsupported properties, placeholder states and other unhandled objects are reported. Embedded layer settings and explicit pen widths and predefined colors carry over. Custom palettes, exact dash patterns and fills can differ from EPLAN. Automatic reconstruction of a complete EPLAN project's wiring and 3D model conversion are outside the 2D decoder. Reimport refreshes unedited graphics with compatible endpoints. Local edits and existing pin geometries take precedence over a conflicting revision.

The definitions `user:eplan-lib:LIBRARY:NUMBER:VARIANT` need not be drawn by hand: `import_eplan_symbols --path <export.epj>` reads them from a project export (PXF) of EPLAN (known by its content, whatever the extension of the file), which carries the symbol libraries of the project's master data: the connection points (with their directions) and graphics of each variant. It also reads the export of a single symbol library (`.esl`, *Master data › Symbols › Export* in EPLAN), named by its root; a project export saved without its master data lists the libraries without their symbols. `--symbols` names the symbols to read (`IEC_symbol/20/0`, or `IEC_symbol/20` for all variants); without it the tool reads the masters its parts' macros could not map that the project has no definition of, so definitions drawn or corrected by hand stay; `--refresh` reads the project's definitions again too. A definition of the same key is replaced, so a changed library symbol is refreshed, and the result lists the replaced keys. The same import is the command `import_eplan_symbol_definitions` of the drawing plugin, which takes the text of the export (`xml`). Only the symbols asked for are parsed, so a large export is read in seconds. Window macros and parts imported before keep their unresolved placements: import them again to map them with the new definitions.

On the desktop the editor takes these definitions by itself from a folder of such symbol library exports: *Settings › General › EPLAN symbol libraries › Choose folder…* (or the same row in the *Parts import* dialog). An import of an EDZ file, a parts file or a window macro then adds the definitions its macros lack from that folder to the project. OpenECraft ships no EPLAN symbol libraries; the folder holds the exports of your own EPLAN, and `parts_import --master_data <folder>` does the same on the command line.
