# Plan 2.14: Overrides per property

Roadmap item [2.14](../phase-2-object-model.md#2-14) (S, needs [2.6](../phase-2-object-model.md#2-6), done). Issue
#1186. Cited code is `master` at `bdc269643`.

## Done-when

A value overridden on one object differs from its level default and the override survives a change of the default.

## What exists today

Most of the item was built with 2.6, 2.7 and 2.37; the done-when is already met and tested.

- **Levels** (`openecraft-model/src/properties.rs`): `OverrideLevel` (`project`, `function`, `object`) and
  `PropDef::override_levels` (empty = all, `library` = none), `PropDef::allows`. `define_property` takes `overrides`;
  the property definition dialog has a check box per level.
- **Writes refuse a level the definition does not allow**: `set` (object), `set_project_default` (project),
  `functions::define` and `merge_library` (function defaults). Clearing a value is always allowed. Every write runs
  inside `Ctx::edit` (commands `set_properties`, `set_project_defaults`, `reset_property`, `define_function`), so it
  is a typed step that undoes.
- **One walk with its source level**: `CHAIN` (own, device, region, function definition, part, page, project, outer,
  default) in `resolve`; `get_origin` gives the value and its `Origin` in one walk; `inherited` the value without
  the object's own; `overridden` an own value that differs from an inherited one. Block properties ask the own and
  the project value before their format (`block_override`).
- **Editor**: the properties panel marks an overridden value (`*`, tooltip with the inherited value) with a reset
  button, and names the origin of an inherited value in the tooltip of its field.
- **Command line / MCP**: `get_properties` shows `origin` and `overridden`; `reset_property` removes the object's
  value; `set_project_defaults` sets or clears the project level.
- **Tests**: `an_override_survives_a_change_of_the_project_default_and_the_levels_are_enforced` (model),
  `a_value_at_a_level_the_definition_does_not_allow_is_refused` and the project default test of `host/tests.rs`.

## What is missing

1. The walk reads every level, also one the definition no longer allows: a project value or a function default
   stored before the definition was narrowed still wins (only `block_override` and the region level checked the
   levels). The value cannot be changed either, as the writes refuse it.
2. An agent cannot see which levels a property allows on an object, nor the value it would fall back to.
3. The editor cannot set or clear the project level: only `set_project_defaults` does.
4. Values stored at a level the definition no longer allows are invisible: nothing lists or removes them.

## Pull requests

1. **The walk honours the levels**. `provide` skips the own, function definition and project levels the
   definition does not allow; `block_override` and `inherited` use it. The value stays in the file and applies again
   when the level is allowed again (narrowing a definition loses nothing). `get_properties` adds `inherited` and
   `levels`. Done when: narrowing a definition to `object` makes a project value stop applying, narrowing it to
   `project` an object's own value, a function default likewise, and allowing every level brings both back, tested
   through the model and the registry.
2. **Project level in the properties panel**. The menu of a row's name sets the value for the whole project or clears the project
   value (`set_project_default` in `Ctx::edit`, one undo step), offered only where the definition allows the
   project level; the tooltip of an overridden value names the level it overrides. Done when: a value set for the
   project from the panel shows on every object without an own value and undoes in one step, tested in the pane.
3. **Values at levels no longer allowed** (this PR). A check `values_at_disallowed_levels` lists them per property and level,
   with a command `remove_disallowed_values` that removes them in one step. Done when: narrowing a definition with
   values at a removed level reports them, and the command removes them in one undoable step, tested.

## Status

- PR 1: built (#1222).
- PR 2: built. `GridEdit::Project` runs `set_project_default` as the step `set_project_value` (the Properties
  pane) or as an open edit (the properties panel); `inherited_origin` gives the level an own value overrides.
- PR 3: built. `properties::disallowed_values` lists the values per property and level (region values count at
  the object level); the check's quick fix and the command `remove_disallowed_values` run
  `remove_disallowed_values` in `Ctx::edit`, one undo step.
