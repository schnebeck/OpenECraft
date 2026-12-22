# Plan 2.44: API surface: operation events, stored scripts

Roadmap item [2.44](../phase-2-object-model.md#2-44) (M, needs 2.3 and 2.12). Design: [automation.md](../../architecture/automation.md#operation-events) ("Operation events", "Stored scripts", AG-28). Cited code is `origin/master` at `555e23083`. Issue #1161.

Short names:

- EXT = `crates/openecraft-core/src/ext.rs`
- HOST = `crates/openecraft-api/src/host.rs`
- PROTO = `crates/openecraft-api/src/external.rs`
- HIST = `crates/openecraft-model/src/history.rs`
- CHG = `crates/openecraft-model/src/changes.rs`
- SES = `crates/openecraft-session/src/session.rs`
- CLI = `cli/src/session.rs`

## Goal and done-when

Roadmap: "A script stored in the project reacts to an operation event and runs the same from the editor, CLI and MCP." Concretely:

1. **Subscribed events.** A plugin, built-in or external, names what it listens to. After a commit it gets only that: no event for a no-op, a refused or rolled-back edit, or a change outside its subscription. Undo and redo are events too.
2. **Origin.** An event says which steps made it: do, undo or redo, the front end and the command.
3. **Object changes.** An event lists per kind of change (created, changed, moved, deleted) and object kind the ids of the objects, never values. A subscription filters by these.
4. **Handlers may edit.** A handler's change is an operation of its own that carries the event that caused it. Loops stop at depth eight.
5. **Stored scripts.** A `script` library item is a list of commands. Saving one registers `script.<key>` as a command in the registry, so the ribbon, the command line and MCP get it. It runs as one batch and one undo step, with a dry run.
6. **Triggers.** A script names an event subscription and runs after a matching commit, the same in all three front ends.

Out of scope: the before-removal check and operation kinds of plugins (2.47), code mode programs (2.50), guest `Subscribe` messages of the session protocol (collaboration items).

## Current state

2.12 already built the change event. What is missing is the filter, the origin, object detail and everything about scripts.

- **One event kind, `changed`.** `ProjectEvent` holds `revision`, page and enclosure ids, `areas` and `everything` (EXT:500-511). A handler is a name and a callback (EXT:517-520), added by `Registry::on_change` (EXT:792-795). It gets every event; there is no filter.
- **The event is derived from the change sets of the history.** `Plugins::change_event` gives none when no plugin listens, when the revision did not move or when the state is the one told before (a refused or taken-back edit) (HOST:286-292). `event_of` maps `ChangeSet` inputs to the event (HOST:884-899).
- **Change sets are coarse.** `Input` is a page, the page list, an enclosure, the layout, a named area or all (CHG:17-30). A created or deleted symbol becomes the page it is on (CHG:120-131). The object kind and the kind of change are lost here.
- **The log knows the origin.** Every log entry has `seq`, `kind` (do, undo, redo) and the `Txn` with `origin` (editor, CLI, MCP, plugin, import) and `command` (`crates/openecraft-model/src/engine/log.rs:10-23`, `crates/openecraft-model/src/engine/txn.rs:15-35`). `History::log` exposes it (HIST:296). Nothing reads it for events.
- **Every front end already delivers.** The editor's `Session::tell_plugins` runs the handlers on a job beside the window and gathers what changes meanwhile (SES:1893-1915). The command line and MCP call `Plugins::project_changed` after each tool (CLI:901-908). The website runs the editor's `Session`.
- **External plugins** declare `"events": ["changed"]` in `describe`; another name refuses the plugin (PROTO:784-792). Each event is one `event` request with the ids, stopped after 30 s (PROTO:35-39). There is no interval and no batching beyond what the editor gathers while a handler runs.
- **Handlers cannot edit.** The callback gets `&Project` (EXT:513).
- **No scripts.** There is no `script` library kind and no `script.` command. Batches exist (`Plugins::run_batch`, 2.18) and run as one undo step.
- **Tests** cover the no-op, refused and joined-batch cases of `change_event` (`crates/openecraft-api/src/host/tests.rs:1162-1230`) and the external `event` request (`crates/openecraft-api/src/external/tests.rs:715-734`).

## Design decisions

1. **Events stay derived from the history.** No second log. `Told` gains the log sequence number told last; the steps of an event are the log entries after it. A log trimmed past that point gives the steps it still has and `everything`.
2. **Subscriptions name areas first, object kinds later.** PR 1 filters by what `ChangeSet` already knows: `pages` (page ids and the page list), `layout` (enclosure ids and the layout) and the named areas (`devices`, `parts`, `structures`, a field of the project). An empty list is everything. Object kinds and kinds of change need a finer change set (PR 2) and extend the same subscription.
3. **A filtered event is a smaller event.** A handler subscribed to `layout` gets an event with the enclosures and `layout` only, never the page ids. An event with `everything` goes to every handler.
4. **Steps, not one origin.** The editor gathers commits while a handler runs, so one event may hold several steps. It lists them: `kind`, `origin`, `command`.
5. **Backwards compatible protocol.** An external plugin's `events` entry is still `"changed"`, or an object `{"event": "changed", "areas": [...]}`. The `event` request gains `steps`. Old plugins and old hosts ignore what they do not know. `API_VERSION` stays.
6. **No front-end code per feature.** Filtering happens in `openecraft_api::tell`, which all front ends call. A front end that delivers events today delivers filtered ones without a change.
7. **Object changes come from typed ops**, not from comparing projects. `TypedOp::Create`, `Delete`, `Move`, `SetProp`, `Update`, `Device`, `RenameDevice` and `PartRow` name the object and its kind (`crates/openecraft-model/src/engine/object.rs:445-482`). `Rebase` and `SetField` stay area changes. One batch of 10,000 changes is one event with 10,000 ids.
8. **A handler's edit is a command run.** It goes through `Plugins::run_txn` with origin `Plugin`, its command named and the causing event's sequence number recorded. A plugin's own steps are not sent back to it unless its subscription asks (`own: true`).
9. **A script is data, not code.** Steps of registered commands with literal or format-expression arguments, `if` and a bounded `for_each`. Validation on save: every command exists, parameters fit, expressions compile. Programs are 2.50.
10. **Scripts are registry entries.** A project's scripts become `script.<key>` commands of a `scripts` plugin built from the project, as report sources are today. Built-in and stored scripts get the same help, parameters and rights checks.

## Pull requests

| PR | Size | Content | Done when |
| --- | --- | --- | --- |
| **1. Subscriptions and steps** | S | `EventHandler::areas`, `Registry::on_change_of`, `ProjectEvent::steps` and `only`, `Told` with the log sequence number, filter in `tell`; external `events` objects with `areas`, `steps` in the `event` request; docs/plugins.md and translations | A plugin in a `Plugins` gets exactly the events it subscribed to after an edit, none after a no-op or rolled-back edit; undo and redo give events with their kind; an external plugin gets only its areas, with steps |
| **2. Object changes** | M | `ChangeSet` keeps per (change kind, object kind) the ids from typed ops; `ProjectEvent::objects`; subscription by `kinds` and `objects`; external fields | A batch of 1,000 symbol moves is one event with 1,000 ids under `moved`/`symbol`; a subscriber to `device` gets nothing for a text edit |
| **3. External delivery** | S | `interval` in `describe` (at least one second): events gathered and sent as one `events` request; catch-up by `since` sequence number while the log holds it | An external plugin with an interval of 2 s gets one request for ten quick edits, in order, none lost |
| **4. Handlers that edit** | M | A handler may answer commands; run as a step with origin `Plugin` and the cause recorded; own steps filtered; chain depth eight, then stopped and logged | A handler that numbers new terminals runs once per edit, its step undoes alone, and a handler that triggers itself stops at depth eight with a log line |
| **5. Stored scripts** | M | Library kind `script` (`scripts/`), parameters and steps, validation, `script.<key>` commands of a project plugin, one batch and undo step, dry run, rights of the caller | A saved script is listed by the command line and MCP and in the ribbon, runs as one undo step, and an invalid one is refused on save naming the step |
| **6. Script triggers** | S | A script's `on` subscription; the host runs it after a matching commit through PR 4 | The roadmap test: a script in the project reacts to an event and runs the same from the editor, the command line and MCP |

PR 1 is merged (#1176), PR 2 too (#1225). PR 3 puts `interval` on an `events` entry (1 to 3,600 s): a timer thread per plugin sends the gathered events as one `events` request; a failed request keeps them for the next with the same `since`; more than `MAX_STEPS` waiting become one event of `everything`; a dropped plugin sends what it gathered. PR 2 checks the names of `kinds` and `objects` of an external plugin; it has no cap on the object lists: a batch lists all of its ids.

## Order

1, then 2 and 5 in parallel, then 3 and 4, then 6. PR 1 is small and changes no stored data. PR 5 adds a library kind and a storage layout number; it needs no events. PR 6 needs 4 and 5.

## Risks

- **Event cost in the editor.** Events run on a job, but every handler is called after every commit. Filtering in `tell` cuts calls, not the job. PR 2's object lists grow with the batch; a cap that falls back to `everything` keeps them bounded.
- **The log is trimmed.** Steps of an event older than the log limit are lost. The event then says `everything`, as it does for a long history today.
- **Handlers that edit can race the user.** A handler's step lands after the user's next edit when the job is slow. PR 4 has to decide whether it rebases on the newer state or is dropped.
- **Area names are not checked.** A misspelled area in a subscription never matches. PR 2 can check names against the list `ChangeSet` gives.
- **Scripts in a project run with the invoker's rights,** but they come with a shared project. The editor should show a script before its first run (question 2).

## Open questions

1. Should a filtered event to an external plugin with no matching change still be sent as a heartbeat for its sequence number? PR 1 sends nothing.
2. Does running a project's script need a confirmation once per project, as macros in office files do?
3. Do MCP clients get `notifications/resources/updated` from these events, or is that part of the session protocol work?
