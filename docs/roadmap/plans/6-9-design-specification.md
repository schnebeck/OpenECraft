# Plan 6.9: pages from a design specification, part drafts from datasheets

Roadmap item [6.9](../phase-6-beyond.md#6-9) (size L, needs 2.3: done 2026-12-12), issue #1247. Cited code is
`master` at `66a30c51e`.

## Goal and done-when

Done when (roadmap): a sample specification yields pages that pass the checks, and a datasheet yields a part draft
for review.

A **design specification** is a small JSON document a person or an agent writes: the project data and the loads,
each with a tag, a description, how it is started and its rated power. OpenECraft turns it into a project. A
**datasheet** is the PDF a manufacturer publishes; OpenECraft reads its text and proposes a part, with the line each
value came from, for a person to confirm. Nothing reads free prose with a language model here: the assistant (6.11)
can write the JSON and read the draft.

## What master already has, and is reused

- The bundled **motor starter templates** (direct on line, star-delta, reversing) in `project_templates::starters`:
  power and control circuit of one motor, sized by formulas from its power (motor protection switch, contactors,
  cross-section, terminals), filled by `project_templates::instantiate`, each clean in the checks
  (`started_projects_pass_the_checks`).
- **Copying pages between projects** with new ids and the device data, parts and symbols they use
  (`transfer::copy_pages_at`), and moving a page with its devices to another function (`ops::set_page_structure`).
- The **project wizard** pattern: a command that replaces the open project with a generated one in one step
  (`generate_meter_cabinet`, `go_on_as` for a working copy).
- Parts server **submissions** that an administrator approves (`portal::Submission`), the **PDF object reader** of
  `openecraft-pdf` (`pdf_comments`: plain and compressed object streams).

Pre-planning (segments with planned devices, page macros) and the configurator are not used: pre-planning waits for
6.19 ([D-R7](../decisions.md#d-r7)), and engineering configuration (F28) is a modular system of its own.

## Pull requests

1. **Specification to pages** (this PR). `openecraft_core::design_spec`: `DesignSpec` (name, description, company, date,
   loads `{tag, description, starter, power_kw}`), `DesignSpec::problems`, `build`. The starter templates draw a feeder
   without their own supply (`project_templates::starter_feeder`): its rails come from interruption points `L1` to
   `PE`, `+24V`, `0V` of one supply page (`=SUP`, circuit breaker and 24 V power supply). Each load's pages move to
   its function (`=M1`) and are copied in. Command `generate_from_specification` of the plugin `project_templates`
   (editor Plugins tab, command line, MCP), one step to undo. Sample `design_spec/sample.json` (three motors, one of
   each starter).
   *Done when:* the sample passes every built-in check (`openecraft-analysis` `design_spec`), the command replaces
   the project in one typed step, and a wrong specification is refused with all its mistakes and changes nothing.
2. **More loads and a table.** PLC inputs and outputs of the starters on a card of their own (`=PLC`), 230 V outlet
   and lighting circuits, 24 V valves; the specification read from CSV / Excel, one load per row, beside the JSON;
   motors above 15 kW once the templates size them.
   *Done when:* a sample with every kind of load passes every check, and the same specification as JSON and as a
   sheet yields the same project.
   *Built:* `Load::kind` (`motor`, `outlet`, `lighting`, `valve`); the free contact 13-14 of each motor protection
   switch reports to an input of `=PLC-A1` (`GEN.PLC-DI16`, the next card every 16 points), each valve hangs on an
   output of `=PLC-A2`; socket outlet (B16, 2.5 mm²) and lighting (B10, 1.5 mm²) circuits take L1, L2, L3 in turn.
   `DesignSpec::from_rows` / `from_file` read the sheet (`design_spec/sample.csv`), `--sheet` of the command and the
   tool `generate_from_specification_file` take it. Motors above 15 kW wait for the templates.
3. **Part draft from a datasheet.** Text of a datasheet PDF read by `openecraft-pdf` (text operators of the content
   streams, FlateDecode); `openecraft_parts::datasheet::draft`: manufacturer, type and order number, rated voltage,
   current and power, dimensions, weight and description, each with the text it came from and a confidence. Tool
   `draft_part_from_datasheet` (command line, MCP: a file) returns the draft; it is saved only as a submission to a
   parts server or by an explicit `add_part`.
   *Done when:* a sample datasheet (a PDF made in the test, with the layout of a public one) yields the expected part
   draft with its sources, and a PDF without text yields an empty draft with a message, not an error.
4. **Editor.** A dialog that edits a specification (table of loads) and generates the project, in the backstage
   beside the templates; the parts window takes a datasheet and shows the draft field by field to accept or change
   before it is saved or submitted. Commands with their place in the ribbon, four languages, documentation
   (`docs/features`) with its translations.
   *Done when:* both work in the editor, covered by tests of their state (`openecraft-panes`), and the shell tests
   pass.

## Risks

- The starter templates size parts up to 15 kW (32 A); a larger motor is refused rather than drawn without parts.
- The generated project is replaced as a whole: hand edits made after a generation are lost by the next one. Keeping
  them is F28.4 (regeneration with stable keys), not this item.
- Datasheets differ in layout and language; PR 3 reads labelled values ("Rated voltage", "Bemessungsspannung") and
  leaves the rest to the review, which is why it is a draft.
