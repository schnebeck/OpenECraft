# Decisions

Every decision the roadmap needs, decided or open, in one list. Decided ones record the choice and the date; open ones
state the question, the options and the recommendation. IDs are stable: `D-AGnn` for the architecture gaps of
[coverage.md](../architecture/coverage.md), `0.n` for the items of [phase 0](phase-0-decisions.md), `D-Sn` for the decisions on storage and sharing of
2026-12-03, `D-OQn` for the
[open questions](../architecture/open-questions.md) of the architecture.

## Architecture gaps

| ID | Question | Decision | Date |
| --- | --- | --- | --- |
| <a id="d-ag02"></a>D-AG02 | What is a connection? ([AG-02](../architecture/coverage.md#ag-02-stable-identity-and-stored-data-of-derived-connections-nets-and-potentials-adr)) | As in EPLAN: connections are generated from the drawing; user data (number, colour, cross-section) is stored on connection definition points placed on the line ([E-06-021](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/06-connections.md)). | 2026-11-30 |
| <a id="d-ag05"></a>D-AG05 | How is the content of a switched-off project option kept? ([AG-05](../architecture/coverage.md#ag-05-options-variants-macros-with-value-sets-and-placeholders-adr)) | **Open.** Options: A, objects stay in place with their option, shown faint or hidden and skipped by reports (EPLAN, [E-12-073](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/12-macros.md)); B, moved to a side store until switched on (current code). Recommendation: A. The user wants to learn how options are used first; left open for someone with that experience to decide (2026-12-03). Macros, variants, placeholders and value sets: [ADR 0017](../adr/0017-macros-as-component-classes.md) proposed (2026-12-05): macros are component classes, symbols declare inputs and draw by conditions. | – |
| <a id="d-ag06"></a>D-AG06 | Is a rule-based configuration layer (EPLAN Engineering Configuration) in scope? ([AG-06](../architecture/coverage.md#ag-06-rule-based-configuration-component-classes-instances-generation-adr)) | Yes, fully integrated in OpenECraft, in Rust on the same engine: component classes, parameters, rules and generation, with provenance of generated objects. | 2026-11-30 |
| <a id="d-ag08"></a>D-AG08 | How are parts positioned in the 3D layout? ([AG-08](../architecture/coverage.md#ag-08-3d-layout-space-assemblies-mates-mounting-logic-drilling-and-nc-data-adr)) | Both, staged: handle and mounting-point pairs with snapping first ([E-16-084](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/16-panel-layout.md)); parametric constraints stored in the same model from the start and kept by a constraint solver later (item 6.17), with no storage change. | 2026-11-30 |
| <a id="d-ag21"></a>D-AG21 | How is a working section defined? ([AG-21](../architecture/coverage.md#ag-21-working-sections-subprojects-and-scoped-rights-adr)) | As in EPLAN: a saved filter ([E-01-140](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/01-project.md)), used for edit rights and exports; a subproject is a branch limited to the section that merges back. | 2026-11-30 |
| <a id="d-ag26"></a>D-AG26 | Is harness and cable design (EPLAN Harness proD, Cable proD) part of the model? ([AG-26](../architecture/coverage.md#ag-26-scope-of-harness-and-cable-design-adr)) | Yes, fully integrated in the editor, in Rust, on the 3D layout, routing and line kinds. | 2026-11-30 |

## Phase 0

| Item | Question | Decision | Date |
| --- | --- | --- | --- |
| <a id="d-0-1"></a>0.1 | Hidden IDs beneath tags and names | Accepted: [ADR 0001](../adr/0001-object-ids.md) | 2026-11-30 |
| <a id="d-0-2"></a>0.2 | Operations as the only write path | Accepted: [ADR 0002](../adr/0002-operations-write-path.md) | 2026-11-30 |
| <a id="d-0-3"></a>0.3 | Project folder, `.oecdb`, `ProjectStore` | Accepted: [ADR 0003](../adr/0003-project-folder-and-store.md). Its database parts are superseded by [0.18](#d-0-18) | 2026-11-30 |
| <a id="d-0-4"></a>0.4 | Incremental analysis off the UI thread | Accepted: [ADR 0004](../adr/0004-incremental-analysis.md) | 2026-11-30 |
| <a id="d-0-5"></a>0.5 | Schema registry with custom properties | Accepted: [ADR 0005](../adr/0005-schema-registry.md) | 2026-11-30 |
| <a id="d-0-6"></a>0.6 | File format 3 | Forward-only: old files convert on open with a backup of the original; only format 3 is written; unknown fields are kept; a standalone converter for very old files. Amended by [D-R5](#d-r5): an older format is upgraded only when the user agrees, and an older app never opens a newer project | 2026-11-30 |
| <a id="d-0-7"></a>0.7 | How long a release is supported | Until the next major release, then 6 more months of security and data-loss fixes | 2026-11-30 |
| <a id="d-0-8"></a>0.8 | Browser storage | The project's JSON files on OPFS, the same files and code as the desktop; IndexedDB only where OPFS is missing. Changed 2026-12-03 by [0.18](#d-0-18); it first said SQLite on OPFS | 2026-11-30 |
| <a id="d-0-9"></a>0.9 | Co-authoring | Local files (and the network-share host and guests of 0.15) are the default; an optional co-authoring server for teams uses the same operations and protocol | 2026-11-30 |
| <a id="d-0-10"></a>0.10 | Governance of content contributions | Pull requests of JSON library items with automated checks (format, rules, translations, clean room, rendering) and maintainer review; manufacturers maintain their own folders | 2026-11-30 |
| <a id="d-0-11"></a>0.11 | EPLAN sample project exports | **Decided 2026-12-03:** the project gets EPLAN project exports and access to an EPLAN installation for item 4.1; the owner of the fork takes responsibility for their use as test data | 2026-12-03 |
| <a id="d-0-12"></a>0.12 | Benchmark projects | **Decided 2026-12-03:** the projects of the upstream maintainer's `scale` example (`cargo run --release -p openecraft-api --example scale -- <pages>`, copies of the demo schematic pages with device tags of their own) are the reference, until a need for other projects is measured. Before: **Open:** the maintainer reviews the content of the generated projects when the benchmark pull request lands | – |
| <a id="d-0-13"></a>0.13 | Standards as library items | Accepted: [ADR 0006](../adr/0006-standards-as-library-items.md) | 2026-11-30 |
| <a id="d-0-14"></a>0.14 | Format language | Accepted: [ADR 0007](../adr/0007-format-language.md), with the syntax of open question 2 below | 2026-11-30 |
| <a id="d-0-15"></a>0.15 | Collaboration on network shares | Accepted: [ADR 0008](../adr/0008-network-share-collaboration.md) | 2026-11-30 |
| <a id="d-0-16"></a>0.16 | Publish the architecture upstream | **Agreed by the maintainer** in [nilres/OpenECraft#362](https://github.com/nilres/OpenECraft/issues/362). The documentation (architecture, ADRs, roadmap) goes upstream as one pull request linked to that issue; the EPLAN reference stays in the fork and is only linked; self-contained features go upstream one pull request each. Proposed to the maintainer: the architecture work continues on a branch of the upstream repository instead of the fork, so everyone can see and build on it, merged into `master` by reviewed pull requests | 2026-12-03 |
| <a id="d-0-17"></a>0.17 | Storage formats: what JSON projects support beside `.oecdb` | Both are project stores ([ADR 0014](../adr/0014-store-capabilities.md)), SQLite the default. Superseded 2026-12-03 by [0.18](#d-0-18) | 2026-12-02 |
| <a id="d-0-18"></a>0.18 | One project store | **Accepted:** JSON files only, [ADR 0015](../adr/0015-json-project-store.md) ([JSON store only](../adr/0015-json-project-store.md#what-is-not-built)). Records named by ObjectId and grouped by ID range, pages split into engineering and graphics files, one canonical form with one property per line everywhere, IDs written `"client.counter"`, client numbers of working copies in `data/clients/` ([plan 3.25](plans/3-25-readable-files.md)); operations journalled at once and folded into the files after idle time, on Save and on close; history, revisions, fast open, search, integrity and branches built on files; SQLite only as a rebuildable cache or index; `openecraft-store-sqlite` only converts `.oecdb` folders back and is removed one release later. Amended by [D-R10](#d-r10): no `.oecdb` project exists, so the crate is deleted without a conversion | 2026-12-03 |
| <a id="d-0-19"></a>0.19 | Locks in shared sessions | **Accepted 2026-12-03.** Object locks held by the one writer: [ADR 0016](../adr/0016-object-locks.md). Taken when an edit starts, released when it ends or after a 30 s lease; the rule per property stays for offline edits and merges | 2026-12-03 |

## Open questions of the architecture

The questions of [open-questions.md](../architecture/open-questions.md):

| # | Decision | Date |
| --- | --- | --- |
| <a id="d-oq1"></a>1 | Default numbering tree: EPLAN's depth with IEC 81346-2 in the upper levels: trade, IEC class, IEC subclass, group (by connection points), definition (general or exact), symbol, variant; plus a cross-reference table to EPLAN's categories for users and the importer | 2026-11-30 |
| <a id="d-oq2"></a>2 | Format-language syntax: spreadsheet-like for simple values, with `let` and `match` for complex ones | 2026-11-30 |
| <a id="d-oq3"></a>3 | Standards shipped: IEC is the default; NFPA, GB, GOST and JIS are selectable per project; work only from public descriptions | 2026-11-30 |
| <a id="d-oq4"></a>4 | Page order may differ from page numbers; a renumber command aligns them, and a check warns before printing or a revision | 2026-11-30 |
| <a id="d-oq5"></a>5 | Support window: see 0.7 | 2026-11-30 |
| <a id="d-oq6"></a>6 | Full history on by default, with a clean-up command; exports leave it out unless asked | 2026-11-30 |
| <a id="d-oq7"></a>7 | Exports carry stable IDs derived from the project and object IDs (name-based UUIDs) in every format with an ID field; imports match by ID first, then by tag | 2026-11-30 |

<a id="d-2026-12-03"></a>
## Storage, journal and sharing (2026-12-03)

Decided in the review of the architecture and the roadmap on 2026-12-03, after decisions 0.18 and 0.19. Items
[3.26](phase-3-project-file.md#3-26), [3.28](phase-3-project-file.md#3-28), [3.30](phase-3-project-file.md#3-30),
[5.11](phase-5-co-authoring.md#5-11), [5.17](phase-5-co-authoring.md#5-17) and [5.18](phase-5-co-authoring.md#5-18)
carry them out.

| ID | Decision |
| --- | --- |
| <a id="d-s1"></a>D-S1 | Two edits of the same property: the user decides, everywhere: in a live session, on a replay after a pull and for offline edits. Edits of different properties merge without a question. |
| <a id="d-s2"></a>D-S2 | One writer per folder, also on one computer: the first program to open a local folder hosts, a second (an editor, the command line, an MCP agent) joins it as a client through `.session`, and the host hands over when it closes. In the browser the first tab of a project hosts and a second tab joins it as a client. |
| <a id="d-s3"></a>D-S3 | The part number is written exactly inside its file; the file name is only a safe representation of it (characters a file system refuses and reserved names escaped, a hash suffix when long, case clashes reported by `check`). |
| <a id="d-s4"></a>D-S4 | IDs: each client's counter counts up from 0. Client numbers are a random unused number per working copy, registered in `data/clients/<n>.json`. A clash (two copies took the same number before either pushed) is found on pull or merge and resolved before the merge: the local copy takes a new client number and its unpushed objects and their references are renumbered. A join to a shared session or the server takes the lowest unused number. |
| <a id="d-s5"></a>D-S5 | One hash algorithm, BLAKE3, for file hashes, `folded.json`, the open cache, snapshots and library items. |
| <a id="d-s6"></a>D-S6 | History segments are dated in UTC; the command line and MCP append to one segment per client and day, not one per run; every line carries a version, the host's sequence number and the session. Amended 2026-12-03 ([review](#d-r)): the command line and MCP append to one segment per client, day and branch, so two branches never write one file; after a merge a segment may follow several segments. |
| <a id="d-s7"></a>D-S7 | A `.oecz` archive carries the history by default; an export without history is a choice. |
| <a id="d-s8"></a>D-S8 | Synced folders (OneDrive, Dropbox) are fine for one user and not supported for shared sessions, which they cannot lock; the editor detects them and warns. |
| <a id="d-s9"></a>D-S9 | Durability: a fold flushes the new files, then the save journal, renames, then flushes the folder; a journal that cannot be written turns the editor read-only with a banner, keeping the operations in memory. |
| <a id="d-s10"></a>D-S10 | The project's files are read and written through one file system layer with an implementation per platform (desktop, OPFS, Android, iOS); git in the editor is desktop only, other platforms work on git projects through the project server. |
| <a id="d-s11"></a>D-S11 | Roadmap order: the **Needs** of an item decide when it can start, not its phase; 2.3 is finished before 1.2 and 1.3; the jobs API (2.5) comes before 1.3 and 1.6; 1.7 is folded into 5.17. Amended by [D-R3](#d-r3): a domain item also waits until the ratchet entries of the areas it changes are converted. |

<a id="d-r"></a>
## Review of the plan (2026-12-03)

Decided by the maintainer after the adversarial review of the roadmap, the plans and the target architecture on
2026-12-03. Each row names the items and files that carry it out.

| ID | Decision |
| --- | --- |
| <a id="d-r1"></a>D-R1 | **Git merges are analysed.** Every automatic value (device tag, wire, page number) is recorded in the history as given automatically. A merge analysis ([3.31](phase-3-project-file.md#3-31)) compares both sides of a git merge since their common base, warns before and after the merge, and offers fixes: names given automatically on both branches are given again, and two devices with the same tag from different branches are reported, never merged automatically. |
| <a id="d-r2"></a>D-R2 | **The network share uses files only, no server locks.** The host holds a lease: its session file `.session/<n>.json`, made by exclusive create and renewed by a heartbeat. A takeover creates the next number after the lease has expired, and the host checks for a higher number before every save and every renewal. Saves are staged in a folder named by the session number, which a new host moves aside first, so a woken old host cannot overwrite anything, to be proven by the failure tests of 5.11 ([ADR 0008](../adr/0008-network-share-collaboration.md#review-2026-12-03-file-lease), [5.11](phase-5-co-authoring.md#5-11)). |
| <a id="d-r3"></a>D-R3 | **Convert as you touch it.** Both ratchet files (`legacy_writes.txt`, `reads_everything.txt`) are frozen: no new entries. A domain item starts when its **Needs** are done and the entries of the areas it changes are converted, in the same pass that adds the area's new-model features, so no area is converted twice. 2.3 ends when no real bypass is left (writes inside an engine step through `Ctx::edit` are not bypasses), 2.4 when `reads_everything.txt` is empty; neither holds domain items back any more. Replaces the spine rule of [phase 2](phase-2-object-model.md) and amends [D-S11](#d-s11). |
| <a id="d-r4"></a>D-R4 | **Undo across sessions is built** in [3.15](phase-3-project-file.md#3-15): after a reopen or a takeover a client undoes its own last changes from the history; an undo is refused, with the reason, when another client changed the same property since, and a git merge or pull is a barrier for properties both sides changed ([operations.md](../architecture/operations.md#undo-across-sessions)). |
| <a id="d-r5"></a>D-R5 | **Older apps never open newer projects.** An app refuses a project of a newer format and names the version needed. A project of an older format is upgraded only when the user agrees, after a backup; without the upgrade it is not opened. In git the upgrade is a commit of its own, and the merge driver refuses a format newer than its own ([versions.md](../architecture/versions.md)). As in EPLAN. Amends [0.6](#d-0-6). |
| <a id="d-r6"></a>D-R6 | **Plugins have the powers of built-in features.** Plugins, in-process and external, define operations and record kinds of their own with undo, redo and merge and conflict rules, and use every hook a built-in feature uses ([2.47](phase-2-object-model.md#2-47), built with the other plugin extension points of phase 2). Until 2.47 is merged, [P-3](#p-3) covers plugin commands. |
| <a id="d-r7"></a>D-R7 | **A later wave.** New items of fluid and process ([F17](phase-4-parity/17-fluid-process.md)), pre-planning ([F18](phase-4-parity/18-preplanning.md)) and the enterprise items 5.5, 5.6, 5.8 and 5.10 wait for [6.19](phase-6-beyond.md#6-19), opened by the maintainer. What is built and used today stays and is kept working (pre-planning segments, planned devices and their lists, the fluid reports), while the new items that extend it (F17.12, F18.14) wait with the rest, since they build on deferred items; the phase-2 model items they rest on (2.28, 2.22, 2.29) are not deferred, so nothing is rebuilt later. Harness (D-AG26) and engineering configuration (D-AG06) stay in scope. The job server of engineering configuration ([F28.11](phase-4-parity/28-engineering-configuration.md#f28-11)) does not wait: it uses the servers' existing sign-in, and single sign-on is added when 5.5 comes (decided 2026-12-03). |
| <a id="d-r8"></a>D-R8 | **The speed gate runs now.** The 500-page benchmark runs in every merge train with limits that only fall; the 2,000- and 5,000-page runs nightly. Decision 0.12 is no longer a precondition ([1.1](phase-1-speed.md#1-1)). |
| <a id="d-r9"></a>D-R9 | **Phase-1 work migrates.** The phase-1 items built on the current model move to the new model in the item named for each in [phase 1](phase-1-speed.md#migration-to-the-new-model); they are checked against the budgets of [speed.md](../architecture/speed.md) then and adjusted where they miss them. |
| <a id="d-r10"></a>D-R10 | **No SQLite project store at all.** No project was ever saved as `.oecdb` (no release wrote it), so [3.24](phase-3-project-file.md#3-24) deletes `openecraft-store-sqlite` without a conversion. Amends [0.18](#d-0-18). |

<a id="d-c"></a>
## Review of contributions (2026-12-16)

Decided by the maintainer after reviewing a week of contributions against the roadmap and the target architecture.

| ID | Decision |
| --- | --- |
| <a id="d-c1"></a>D-C1 | **Foundations first.** A feature beyond EPLAN parity (phase 6), or a new slice of a phase-4 feature, starts only when the foundation items it would store its data in or build on are done: the object model and operations (phase 2), the project file and library items (phase 3), and the domain item it extends (for example rooms from walls, 6.20). Its **Needs** name those items, so the Needs rule ([D-S11](#d-s11)) holds it back. Until then an area gets bug fixes and content, not new features. Applied first to [6.5](phase-6-beyond.md#6-5) (#565). |
| <a id="d-c2"></a>D-C2 | **Roadmap rows change by decision.** The scope, size and Needs of a roadmap item change only by a maintainer decision recorded here or in the item's plan, not inside the pull request that builds the item. A pull request that needs a larger item proposes the change in an issue first. |

<a id="d-plc"></a>
## The simulation against an external PLC (2026-12-21)

Decided by the maintainer for [plan 6.1, PLC link](plans/6-1-plc-link.md) (#847), answering the open questions of the issue.

| ID | Decision |
| --- | --- |
| <a id="d-plc1"></a>D-PLC1 | **PLC gateways, not a built-in vendor.** The simulation links to an external PLC through a new `Registry` extension point, `plc_backends`. The Structured Text interpreter is its built-in entry; external plugins declare PLC gateways: programs the editor starts once per simulation run and talks to in JSON lines over stdin and stdout. Vendor adapters (TwinCAT over ADS first) live outside the editor's build. They are process plugins, tier 1 of [ADR 0018](../adr/0018-extensions-and-code-mode.md): the WASM plugins of [2.13](phase-2-object-model.md#2-13) have no network. The editor's thread never talks to a gateway. |
| <a id="d-plc2"></a>D-PLC2 | **Connection settings belong to the machine.** The chosen gateway and its arguments (AmsNetId, endpoint, GVL name) are stored by the editor per machine and given on the command line; the project stores nothing of them. |
| <a id="d-plc3"></a>D-PLC3 | **No ADS library in the editor.** The editor, the command line and the MCP server get no dependency on a vendor's protocol (no `ads` crate); ADS is in the TwinCAT adapter. |
| <a id="d-plc4"></a>D-PLC4 | **The project check never uses a gateway.** The check `simulation_scenarios` plays the scenarios with the built-in program, so it gives the same result on every machine and in CI. Playing them against a gateway is `simulate --plc` (command line, MCP) and *Play scenario* in the editor. |
| <a id="d-plc5"></a>D-PLC5 | **Built now.** The PLC link is built before the Needs of [6.1](phase-6-beyond.md#6-1) (2.4, 3.12) are done, an exception to [D-C1](#d-c1): it stores nothing in the project, reads no query and uses no branch. Its steps go into one pull request, a commit per step. The rest of 6.1 keeps its Needs. |

## Provisional defaults

Chosen so that work can go on; each waits for the maintainer's confirmation and is changed if he decides otherwise.
They answer the open questions of the [implementation plans](plans/).

| ID | Question | Provisional default |
| --- | --- | --- |
| <a id="p-1"></a>P-1 | 2.3: may an interim coarse `Op::Legacy` exist? | Yes, until every area writes typed operations; the last pull request of 2.3 deletes it. **Closed 2026-12-03:** `Op::Legacy` was deleted in 2.3 PR 16; the writes left in `legacy_writes.txt` are converted as each area is touched ([D-R3](#d-r3)) |
| <a id="p-2"></a>P-2 | 2.3: where does the operation engine live? | A module of `openecraft-core`; a crate of its own only if the layer rules require it. Changed 2026-12-02: core is split along its layers as item [2.45](phase-2-object-model.md#2-45); the engine moves out with the model step |
| <a id="p-3"></a>P-3 | 2.3: operations from external plugins | External plugins keep calling commands; the engine records what they change as operations; the protocol stays compatible |
| <a id="p-4"></a>P-4 | 2.4: own query engine or `salsa` | A small engine of our own in a generic crate `openecraft-query`: deterministic, cancellable, the same in WASM |
| <a id="p-5"></a>P-5 | 2.4: old checks and reports that read the whole project | Allowed behind a coarse "reads everything" wrapper until they are converted. Added 2026-12-02: the wrapper gets a ratchet file like `legacy_writes.txt`, added by the 2.4 pull request that introduces it; its counts only fall |
| <a id="p-6"></a>P-6 | 2.6: units and IDs of built-in properties | Built-in properties get a fixed ID range; stored values keep their current units until a conversion step moves them to SI. That step is the upgrade that moves built-in values into rows (owner, 2026-12-19, [#1211](https://github.com/nilres/OpenECraft/issues/1211)) |
| <a id="p-7"></a>P-7 | 3.1: order and first schema | Pull requests 1 to 3 may start before 2.1; the first SQLite schema holds JSON rows, typed tables follow as migrations; the `.oecp` split folder stays readable, not written; the project server keeps its storage until phase 5; the browser keeps its autosave until 3.14. Changed by [0.17](#d-0-17): the `.oecp` split folder stays a writable store. Superseded by [0.18](#d-0-18): there is no SQLite schema; the split files are the store |

## Questions waiting for the maintainer

Asked one at a time, each with an explanation, a recommendation and what EPLAN does:

1. The 14 rows marked as left out of the roadmap (groups A to D; EEC formats; EEC diagram editor).
2. [D-AG05](#d-ag05): how the content of a switched-off project option is kept.
3. [0.12](#d-0-12): review of the content of the generated benchmark projects.
4. Confirm the provisional defaults [P-1 to P-7](#provisional-defaults).
5. The limits of the 5,000-page benchmark, which were extrapolated, not measured.
