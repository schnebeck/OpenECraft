//! Property database commands: property definitions, values of all objects, function
//! definitions, placement schemes and property library files.

use crate::builtin::common::int_in;
use crate::params::{optional, param, Args, Kind};
use crate::{Ctx, Info, Plugin, Registry};
use super::{add_ctx_commands, info, CtxSpec};
use openecraft_core::block_format::{self, tables};
use openecraft_core::format_lang::Value as FormatValue;
use openecraft_core::functions::{self, FnCategory, FunctionDef};
use openecraft_core::model::{ArrangedKind, Project};
use openecraft_core::parts::FnKind;
use openecraft_core::properties::{self, DataType, FormatDef, Group, Object, ObjectClass, Origin, OverrideLevel, PropDef, PropId, PropValue, Protection, Replacement, ReplacementTable};
use openecraft_core::schema::path::{self, Comparison, Path};
use openecraft_core::schema::{self, Schema};
use openecraft_core::props::{self, Scheme};
use openecraft_i18n::{tr, tr_const, tr_fmt};
use serde_json::{json, Map, Value};

mod placement;

pub struct Properties;

impl Plugin for Properties {
    fn info(&self) -> Info {
        info("properties", tr_const!("Properties"), tr_const!("Property and function definitions, property values and placement schemes"))
    }

    fn register(&self, reg: &mut Registry) -> Result<(), String> {
        add_ctx_commands(reg, CTX_COMMANDS)
    }
}

/// The commands of the area, run through a [`Ctx`]: those that read take `ctx.project()`, the
/// others change the project in one `Ctx::edit`, so each is one named step of typed ops.
pub static CTX_COMMANDS: &[CtxSpec] = &[
    CtxSpec {
        name: "rename_cable",
        help: tr_const!("Renames a cable and updates its references throughout the project"),
        params: &[
            param("cable", Kind::Str, tr_const!("Cable tag")),
            param("tag", Kind::Str, tr_const!("New tag")),
            optional("id", Kind::Int, tr_const!("Id of the cable, for cables that share the tag (old files)")),
        ],
        run: |c, a| c.edit(|prj| rename_cable(prj, a)),
    },
    CtxSpec {
        name: "list_function_parts",
        help: tr_const!("Lists the selected part and editable attribute values of every placed function"),
        params: &[],
        run: |c, a| list_function_parts(c.project(), a),
    },
    CtxSpec {
        name: "list_property_definitions",
        help: tr_const!("Lists the property definitions (built-in and user defined) with object class, group, type and unit"),
        params: &[
            optional("class", Kind::Str, tr_const!("project, page, device, function, terminal, plc, cable or part")),
            optional("filter", Kind::Str, tr_const!("Part of the key or name")),
        ],
        run: |c, a| list_definitions(c.project(), a),
    },
    CtxSpec {
        name: "define_property",
        help: tr_const!("Defines a user property or changes it"),
        params: &[
            param("key", Kind::Str, tr_const!("Key, e.g. user.customer_code")),
            param("name", Kind::Str, tr_const!("Name")),
            param("class", Kind::Str, tr_const!("project, page, device, function, terminal, plc or cable")),
            optional("type", Kind::Str, tr_const!("text, multiline, integer, number, bool, choice, date, link or quantity (default text)")),
            optional("unit", Kind::Str, tr_const!("Unit, e.g. kW")),
            optional("choices", Kind::Str, tr_const!("Values of a selection list separated by commas")),
            optional("indices", Kind::Int, tr_const!("Number of indexed values (0 = a single value)")),
            optional("default", Kind::Str, tr_const!("Value while none is set")),
            optional("description", Kind::Str, tr_const!("Description")),
            optional("id", Kind::Int, tr_const!("Id of the property to change (the key must stay the same, see rename_property)")),
            optional("kinds", Kind::Str, tr_const!("Object classes the property applies to, separated by commas (default: the class)")),
            optional("unit_group", Kind::Str, tr_const!("Unit group of a quantity, e.g. power; values are stored in SI")),
            optional("bounds", Kind::Str, tr_const!("Smallest and largest value as min..max, either side may be left out")),
            optional("pattern", Kind::Str, tr_const!("Regular expression a value has to match")),
            optional("protection", Kind::Str, tr_const!("none, read_only (only imports, scripts and plugins change its values) or locked (nothing changes them); without it the protection stays as it is")),
            optional("overrides", Kind::Str, tr_const!("Levels at which a value may be set, separated by commas: project, function, object (default: all; library: none)")),
            optional("format", Kind::Str, tr_const!("Format that computes the value (a block property); an empty text removes it, without it a format stays as it is. A value set at an allowed override level wins over it")),
            optional("inherit_from_region", Kind::Bool, tr_const!("An object without a value of its own takes the value of the innermost region that contains it and has one")),
            optional("translate", Kind::Bool, tr_const!("The values are texts in the source language: the dictionary translates them and missing_words lists them (text properties only; left out, a redefinition keeps the flag)")),
        ],
        run: |c, a| c.edit(|prj| define_property(prj, a)),
    },
    CtxSpec {
        name: "eval_format",
        help: tr_const!("Evaluates a format for an object: its value, the steps taken, the properties it read and the errors"),
        params: &[OBJECT, param("text", Kind::Str, tr_const!("The format, e.g. join(\" / \", name, device.rated_voltage)"))],
        run: |c, a| eval_format(c.project(), a),
    },
    CtxSpec {
        name: "check_format",
        help: tr_const!("Checks the text of a format without evaluating it: its syntax, the properties its names stand for and the steps it is estimated to take"),
        params: &[
            param("text", Kind::Str, tr_const!("The format, e.g. join(\" / \", name, device.rated_voltage)")),
            optional("class", Kind::Str, tr_const!("Object class of the property the format is for, which decides what its names can mean (default: device)")),
        ],
        run: |c, a| check_format(c.project(), a),
    },
    CtxSpec {
        name: "define_replacement_table",
        help: tr_const!("Defines a replacement table for the function replace of formats (the project's own or a global one that travels with the property library), or changes it"),
        params: &[
            param("name", Kind::Str, tr_const!("Name of the table, e.g. wire_colours; replace(value, \"wire_colours\") reads it")),
            param("entries", Kind::Object, tr_const!("The values and the texts that replace them, e.g. {\"PE\": \"green-yellow\"}")),
            optional("level", Kind::Str, tr_const!("project (default) or global: a global table is exported and imported with the property library")),
            optional("fallback", Kind::Bool, tr_const!("A project table asks the global table of the same name for the values it does not list; without it a value it lacks stays as it is")),
        ],
        run: |c, a| c.edit(|prj| define_replacement_table(prj, a)),
    },
    CtxSpec {
        name: "remove_replacement_table",
        help: tr_const!("Removes a replacement table; one that a format names is kept as long as no table of that name stays at the other level"),
        params: &[
            param("name", Kind::Str, tr_const!("Name of the table")),
            optional("level", Kind::Str, tr_const!("project (default) or global")),
        ],
        run: |c, a| c.edit(|prj| remove_replacement_table(prj, a)),
    },
    CtxSpec {
        name: "rename_property",
        help: tr_const!("Gives a user property a new key; its id, values and placements stay"),
        params: &[
            param("property", Kind::Str, tr_const!("Key or id of the property")),
            param("key", Kind::Str, tr_const!("New key, e.g. user.customer_number")),
        ],
        run: |c, a| c.edit(|prj| rename_property(prj, a)),
    },
    CtxSpec {
        name: "query_property",
        help: tr_const!("Finds the objects whose property path has a value, or one that satisfies a comparison such as > 5 kW"),
        params: &[
            param("path", Kind::Str, tr_const!("Property path, e.g. device.rated_power, rated_power or device.part.manufacturer")),
            optional("compare", Kind::Str, tr_const!("Operator and value: =, !=, <, <=, >, >= or ~ (contains), e.g. \"> 5 kW\"; without it every object with a value")),
            optional("kind", Kind::Str, tr_const!("Object class to search (default: the first name of the path)")),
        ],
        run: |c, a| query_property(c.project(), a),
    },
    CtxSpec {
        name: "remove_property_definition",
        help: tr_const!("Removes a user property with all its values and placements"),
        params: &[param("key", Kind::Str, tr_const!("Key"))],
        run: |c, a| c.edit(|prj| remove_definition(prj, a)),
    },
    CtxSpec {
        name: "get_properties",
        help: tr_const!("Lists the properties of an object with their values and where they come from"),
        params: &[
            OBJECT,
            optional("all", Kind::Bool, tr_const!("Also properties without a value")),
            optional("filter", Kind::Str, tr_const!("Part of the key or name")),
        ],
        run: |c, a| get_properties(c.project(), a),
    },
    CtxSpec {
        name: "set_properties",
        help: tr_const!("Sets property values of an object; an empty value removes it"),
        params: &[OBJECT, param("values", Kind::Object, tr_const!("Property keys and values, e.g. {\"device.rated_power\": \"5.5 kW\"}"))],
        run: |c, a| c.edit(|prj| set_properties(prj, a)),
    },
    CtxSpec {
        name: "reset_property",
        help: tr_const!("Removes the value of an object so that the inherited one shows again"),
        params: &[OBJECT, param("keys", Kind::Str, tr_const!("Property keys separated by commas"))],
        run: |c, a| c.edit(|prj| reset_property(prj, a)),
    },
    CtxSpec {
        name: "freeze_property",
        help: tr_const!("Turns the value a property's format computes into the object's own value (one undo step); reset_property lets the format apply again"),
        params: &[OBJECT, param("keys", Kind::Str, tr_const!("Property keys separated by commas"))],
        run: |c, a| c.edit(|prj| freeze_property(prj, a)),
    },
    CtxSpec {
        name: openecraft_core::model::protection::SET_PROTECTION,
        help: tr_const!("Protects a page, a function or a device, or removes its protection: a protected object cannot be changed or deleted, a protected device keeps its parts and its functions"),
        params: &[
            param("object", Kind::Str, tr_const!("page:<name>, function:<id> or device:<tag>")),
            optional("off", Kind::Bool, tr_const!("Remove the protection instead")),
            optional("source", Kind::Str, tr_const!("manual (default) or automatic: an automatic change never removes a manual protection")),
        ],
        run: |c, a| c.edit(|prj| set_protection(prj, a)),
    },
    CtxSpec {
        name: "set_project_defaults",
        help: tr_const!("Sets property values for the whole project, below the function definition and the object's own value; an empty value removes it"),
        params: &[param("values", Kind::Object, tr_const!("Property keys and values, e.g. {\"device.rated_power\": \"5.5 kW\"}"))],
        run: |c, a| c.edit(|prj| set_project_defaults(prj, a)),
    },
    CtxSpec {
        name: "remove_disallowed_values",
        help: tr_const!("Removes the property values kept at levels their definitions no longer allow, in one undo step (the check values_at_disallowed_levels lists them)"),
        params: &[],
        run: |c, _| c.edit(remove_disallowed_values),
    },
    CtxSpec {
        name: "list_function_definitions",
        help: tr_const!("Lists the function definitions with category, function template kind, letter, default symbol and usage"),
        params: &[optional("filter", Kind::Str, tr_const!("Part of the key or name"))],
        run: |c, a| list_functions(c.project(), a),
    },
    CtxSpec {
        name: "define_function",
        help: tr_const!("Defines a reusable project function definition or changes it"),
        params: &[
            param("key", Kind::Str, tr_const!("Key, e.g. user.coupling_relay")),
            optional("from", Kind::Str, tr_const!("Definition to start from")),
            optional("name", Kind::Str, tr_const!("Name")),
            optional("letter", Kind::Str, tr_const!("Identifying letter")),
            optional("symbol", Kind::Str, tr_const!("Default symbol key")),
            optional("pins", Kind::Str, tr_const!("Connection point designations separated by commas or blanks")),
            optional("scheme", Kind::Str, tr_const!("Placement scheme")),
            optional("through", Kind::Str, tr_const!("Pairs of connection points the current passes through, e.g. 1:2 3:4 5:6 N:N' (a direct energy meter); empty: none")),
            optional("pass_potential", Kind::Bool, tr_const!("The potential continues through the poles (1 to 2, 3 to 4, N to N'): the wires after them take its colour and cross-section; without it as the function template has it")),
            optional("residual_release", Kind::Bool, tr_const!("A circuit breaker with a residual current release (RCBO); without it as the built-in definition of its symbol has it")),
            optional("defaults", Kind::Object, tr_const!("Default property values")),
            optional("description", Kind::Str, tr_const!("Description")),
        ],
        run: |c, a| c.edit(|prj| define_function(prj, a)),
    },
    CtxSpec {
        name: "remove_function_definition",
        help: tr_const!("Removes a project function definition; its symbols go back to their built-in one"),
        params: &[param("key", Kind::Str, tr_const!("Key"))],
        run: |c, a| c.edit(|prj| remove_function(prj, a)),
    },
    CtxSpec {
        name: "assign_function_definition",
        help: tr_const!("Assigns a function definition to a placed symbol (designations and scheme are taken over)"),
        params: &[param("id", Kind::Int, tr_const!("Symbol id")), param("function", Kind::Str, tr_const!("Function definition key"))],
        run: |c, a| c.edit(|prj| assign_function(prj, a)),
    },
    CtxSpec {
        name: "list_property_schemes",
        help: tr_const!("Lists the placement schemes with their properties and the number of symbols using them"),
        params: &[],
        run: |c, a| list_schemes(c.project(), a),
    },
    CtxSpec {
        name: "save_property_scheme",
        help: tr_const!("Saves the properties placed at a symbol as a placement scheme"),
        params: &[param("name", Kind::Str, tr_const!("Name of the scheme")), param("id", Kind::Int, tr_const!("Symbol id"))],
        run: |c, a| c.edit(|prj| save_scheme(prj, a)),
    },
    CtxSpec {
        name: "rename_property_scheme",
        help: tr_const!("Renames a placement scheme of the project; symbols, symbol variants and function definitions keep using it"),
        params: &[param("name", Kind::Str, tr_const!("Name or ID of the scheme")), param("new_name", Kind::Str, tr_const!("New name"))],
        run: |c, a| c.edit(|prj| rename_scheme(prj, a)),
    },
    CtxSpec {
        name: "apply_property_scheme",
        help: tr_const!("Places the properties of a scheme at symbols; without ids it is placed again at all symbols using it"),
        params: &[param("name", Kind::Str, tr_const!("Name of the scheme")), optional("ids", Kind::Ids, tr_const!("Symbol ids"))],
        run: |c, a| c.edit(|prj| apply_scheme(prj, a)),
    },
    CtxSpec {
        name: "list_unused_property_schemes",
        help: tr_const!("Lists the project's placement schemes that no symbol was taken from and that are no default of a symbol or function definition"),
        params: &[],
        run: |c, a| list_unused_schemes(c.project(), a),
    },
    CtxSpec {
        name: "edit_property_schemes",
        help: tr_const!("Changes a setting of many placement schemes at once (all project schemes, or the named ones) and places them again at the symbols using them"),
        params: &[
            optional("schemes", Kind::Str, tr_const!("Names of the schemes separated by commas (empty: all project schemes)")),
            optional("target", Kind::Str, tr_const!("What to change: properties (default), pin_labels or contact_image")),
            optional("key", Kind::Str, tr_const!("Only the placed property with this key (target properties)")),
            optional("settings", Kind::Object, tr_const!("Settings by the names of place_property (target properties) or of arrange_symbol_text")),
            optional("remove", Kind::Bool, tr_const!("Remove the entry of pin_labels or contact_image instead")),
        ],
        run: |c, a| c.edit(|prj| edit_schemes(prj, a)),
    },
    CtxSpec {
        name: "arrange_symbol_text",
        help: tr_const!("Sets how the connection point designations or the contact image of a symbol are drawn: text settings, height, angle and shift"),
        params: &[
            param("id", Kind::Int, tr_const!("Symbol id")),
            param("target", Kind::Str, tr_const!("pin_labels or contact_image")),
            optional("settings", Kind::Object, tr_const!("font, width_factor, bold, italic, underline, color, layer, hidden, size, angle, dx, dy")),
            optional("remove", Kind::Bool, tr_const!("Remove the entry: the texts are drawn as without an arrangement")),
        ],
        run: |c, a| on_symbol_page(c, a, arrange_symbol_text),
    },
    CtxSpec {
        name: "set_default_property_scheme",
        help: tr_const!("Makes a placement scheme the default of a symbol variant: new symbols of it get its properties (empty scheme: none)"),
        params: &[param("symbol", Kind::Str, tr_const!("Symbol library key")), optional("scheme", Kind::Str, tr_const!("Name of the scheme"))],
        run: |c, a| c.edit(|prj| set_default_scheme(prj, a)),
    },
    CtxSpec {
        name: "place_property",
        help: tr_const!("Shows a property as a text beside a symbol, or changes the settings of the text already placed: text, format, text box, alignment box, value and unit and position"),
        params: placement::PARAMS,
        run: |c, a| on_symbol_page(c, a, place_property),
    },
    CtxSpec {
        name: "remove_placed_property",
        help: tr_const!("Removes a property text placed beside a symbol (every copy of the key)"),
        params: &[param("id", Kind::Int, tr_const!("Symbol id")), param("key", Kind::Str, tr_const!("Property key"))],
        run: |c, a| on_symbol_page(c, a, remove_placed_property),
    },
];

const OBJECT: super::Param = param("object", Kind::Str, tr_const!("project, page:<name>, device:<tag>, function:<symbol id>, cable:<tag> or part:<number>"));

fn class_of(text: &str) -> Result<ObjectClass, String> {
    ObjectClass::from_key(text).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown object class: {}", text)))
}

fn def_json(d: &PropDef) -> Value {
    json!({
        "key": d.key,
        "name": d.title(),
        "id": d.id.0,
        "id_text": d.id.to_string(),
        "class": d.class.key(),
        "kinds": d.kinds.iter().map(|k| k.key()).collect::<Vec<_>>(),
        "unit_group": d.unit_group,
        "group": d.group.title(),
        "type": d.ty.key(),
        "unit": d.unit,
        "bounds": d.bounds.map(|b| json!({ "min": b.min, "max": b.max })),
        "pattern": d.pattern,
        "protection": match d.protection {
            Protection::None => "none",
            Protection::ReadOnly => "read_only",
            Protection::Locked => "locked",
            Protection::Unknown => "unknown",
        },
        "choices": d.choices,
        "indices": d.indices,
        "read_only": d.read_only,
        "format": d.format.text,
        "inherit_from_region": d.inherit_from_region,
        "translate": d.translate,
        "builtin": d.builtin,
        "overrides": OverrideLevel::ALL.into_iter().filter(|l| d.allows(*l)).map(OverrideLevel::key).collect::<Vec<_>>(),
    })
}

fn list_definitions(prj: &Project, a: &Args) -> Result<Value, String> {
    let class = a.str("class").map(class_of).transpose()?;
    let f = a.str("filter").unwrap_or_default().to_lowercase();
    let list = properties::all_defs(prj)
        .filter(|d| class.is_none_or(|c| schema::applies(d, c)))
        .filter(|d| f.is_empty() || d.key.contains(&f) || d.title().to_lowercase().contains(&f))
        .map(def_json);
    Ok(Value::Array(list.collect()))
}

fn kinds_of(text: &str) -> Result<Vec<ObjectClass>, String> {
    let mut kinds = Vec::new();
    for k in text.split(',').map(str::trim).filter(|k| !k.is_empty()) {
        let kind = class_of(k)?;
        if kind == ObjectClass::Part {
            return Err(tr("Part data is maintained in the parts management").into());
        }
        if !kinds.contains(&kind) {
            kinds.push(kind);
        }
    }
    Ok(kinds)
}

fn define_property(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let key = a.req("key").trim();
    if let Some(id) = a.int("id") {
        let found = u64::try_from(id).ok().and_then(|id| Schema::of(prj).by_id(PropId::from_number(id)).filter(|d| !d.builtin).map(|d| d.key.clone()));
        match found {
            None => return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No user defined property {}", id))),
            Some(k) if k != key => return Err(tr_fmt!("Property {} has the key {}: rename it with rename_property", id, k)),
            Some(_) => {}
        }
    }
    let ty = match a.str("type") {
        Some(t) => DataType::from_key(t).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown data type: {}", t)))?,
        None => DataType::Text,
    };
    let class = class_of(a.req("class"))?;
    let kinds = kinds_of(a.str("kinds").unwrap_or_default())?;
    if !kinds.is_empty() && !kinds.contains(&class) {
        return Err(tr_fmt!("The kinds must include the class {}", class.key()));
    }
    let d = PropDef {
        key: a.req("key").trim().into(),
        name: a.req("name").trim().into(),
        class,
        group: Group::User,
        ty,
        unit: a.str("unit").unwrap_or_default().into(),
        choices: a.str("choices").unwrap_or_default().split(',').map(|c| c.trim().to_string()).filter(|c| !c.is_empty()).collect(),
        indices: int_in(a, "indices", 0, 500)?.unwrap_or(0) as u16,
        default: a.str("default").unwrap_or_default().into(),
        description: a.str("description").unwrap_or_default().into(),
        kinds,
        unit_group: a.str("unit_group").unwrap_or_default().trim().into(),
        bounds: properties::parse_bounds(a.str("bounds").unwrap_or_default())?,
        pattern: a.str("pattern").unwrap_or_default().into(),
        protection: match a.str("protection").map(str::trim) {
            Some("" | "none") => Protection::None,
            Some("read_only") => Protection::ReadOnly,
            Some("locked") => Protection::Locked,
            Some(other) => return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown protection {} (use none, read_only or locked)", other))),
            None => properties::def(prj, key).map(|d| d.protection).unwrap_or_default(),
        },
        override_levels: match a.str("overrides").map(str::trim).filter(|t| !t.is_empty()) {
            Some(text) => OverrideLevel::parse_list(text)?,
            None => Vec::new(),
        },
        // Redefining a property without a format keeps its format; an empty one removes it.
        format: FormatDef {
            text: match a.str("format") {
                Some(text) => text.to_string(),
                None => properties::def(prj, key).map(|d| d.format.text.clone()).unwrap_or_default(),
            },
            ..Default::default()
        },
        // Left out keeps the flag, like the format.
        inherit_from_region: match a.value("inherit_from_region").filter(|v| !v.is_null()) {
            Some(_) => a.flag("inherit_from_region"),
            None => properties::def(prj, key).is_some_and(|d| d.inherit_from_region),
        },
        translate: match a.value("translate").filter(|v| !v.is_null()) {
            Some(_) => a.flag("translate"),
            None => properties::def(prj, key).is_some_and(|d| d.translate),
        },
        ..Default::default()
    };
    if a.flag("translate") && !matches!(ty, DataType::Text | DataType::MultiLine) {
        return Err(tr_fmt!("{} cannot be translated: only the values of text properties can", key));
    }
    // Asked for, the flag must take effect; kept from before, `define` drops it when it no longer can.
    if a.value("inherit_from_region").is_some_and(|v| v.as_bool() == Some(true)) && !(properties::inherits_from_regions(&d) && d.format.is_empty()) {
        return Err(tr_fmt!("{} cannot take the value of a region: only properties of devices, functions, terminals and PLC points without a format that allow a value per object can", key));
    }
    properties::define(prj, d)?;
    Ok(def_json(properties::def(prj, key).unwrap()))
}

fn table_level(a: &Args) -> Result<tables::Level, String> {
    match a.str("level") {
        None => Ok(tables::Level::Project),
        Some(l) => tables::Level::from_key(l).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown level {}: use project or global", l))),
    }
}

fn define_replacement_table(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let level = table_level(a)?;
    let entries: Vec<Replacement> = a
        .value("entries")
        .and_then(Value::as_object)
        .map(|o| {
            o.iter()
                .map(|(from, to)| Replacement { value: from.clone(), text: to.as_str().map_or_else(|| to.to_string(), String::from) })
                .collect()
        })
        .unwrap_or_default();
    let table = ReplacementTable { name: a.req("name").to_string(), entries, fallback: a.flag("fallback") };
    let (name, n, fallback) = (table.name.clone(), table.entries.len(), table.fallback);
    tables::define(&mut prj.property_db, level, table)?;
    Ok(json!({ "name": name, "level": level.key(), "entries": n, "fallback": fallback }))
}

fn remove_replacement_table(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let level = table_level(a)?;
    let n = tables::remove(&mut prj.property_db, level, a.req("name"))?;
    Ok(json!({ "name": a.req("name"), "level": level.key(), "entries_removed": n }))
}

fn eval_format(prj: &Project, a: &Args) -> Result<Value, String> {
    let obj = Object::parse(prj, a.req("object"))?;
    let text = a.req("text");
    match block_format::evaluate_text(prj, &obj, text) {
        Err(e) => Ok(json!({ "object": obj.title(prj), "text": "", "type": "error", "steps": 0, "reads": [], "errors": [block_format::describe(text, &e)] })),
        Ok(c) => {
            let errors: Vec<String> = match &c.value {
                FormatValue::Error(m) => vec![m.clone()],
                _ => Vec::new(),
            };
            let shown = if errors.is_empty() { c.value.text() } else { block_format::ERROR_TEXT.to_string() };
            let reads: Vec<Value> = c.reads.iter().map(|r| json!({ "object": r.object, "property": r.key })).collect();
            Ok(json!({ "object": obj.title(prj), "text": shown, "type": c.value.kind(), "steps": c.steps, "reads": reads, "errors": errors }))
        }
    }
}

fn check_format(prj: &Project, a: &Args) -> Result<Value, String> {
    let class = match a.str("class").map(str::trim).filter(|c| !c.is_empty()) {
        Some(c) => class_of(c)?,
        None => ObjectClass::Device,
    };
    let c = block_format::check(prj, class, a.req("text"));
    Ok(json!({
        "ok": c.errors.is_empty(),
        "errors": c.errors,
        "cost": c.cost,
        "expensive": c.cost > block_format::EXPENSIVE_STEPS,
        "limit": block_format::EXPENSIVE_STEPS,
        "reads": c.reads,
    }))
}

fn rename_property(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let which = a.req("property").trim();
    let schema = Schema::of(prj);
    let def = match PropId::parse(which) {
        Some(id) => schema.by_id(id),
        None => schema.by_name(which),
    };
    let id = def.map(|d| d.id).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No user defined property {}", which)))?;
    let moved = schema::rename(prj, id, a.req("key").trim())?;
    Ok(json!({ "property": def_json(Schema::of(prj).by_id(id).unwrap()), "values_moved": moved }))
}

fn query_property(prj: &Project, a: &Args) -> Result<Value, String> {
    let path = Path::parse(a.req("path"))?;
    let kind = match a.str("kind").map(str::trim).filter(|k| !k.is_empty()) {
        Some(k) => class_of(k)?,
        None => path.kind().ok_or_else(|| tr("Give the object class (kind) to search").to_string())?,
    };
    let compare = a.str("compare").filter(|c| !c.trim().is_empty()).map(Comparison::parse).transpose()?;
    let mut found = Vec::new();
    for obj in path::objects(prj, kind) {
        let (value, unit) = path::resolve_with_unit(prj, &obj, &path)?;
        let hit = match &compare {
            Some(c) => c.matches(&value, unit)?,
            None => value != PropValue::None,
        };
        if hit {
            found.push(json!({ "object": path::reference(prj, &obj), "title": obj.title(prj), "value": value.to_text() }));
        }
    }
    Ok(json!({ "path": path.to_string(), "kind": kind.key(), "count": found.len(), "objects": found }))
}

fn remove_definition(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let n = properties::undefine(prj, a.req("key"))?;
    Ok(json!({ "key": a.req("key"), "values_removed": n }))
}

fn origin_key(o: Origin) -> &'static str {
    match o {
        Origin::None => "none",
        Origin::Stored => "set",
        Origin::Model => "model",
        Origin::FunctionDefinition => "function_definition",
        Origin::Device => "device",
        Origin::Region => "region",
        Origin::Part => "part",
        Origin::Page => "page",
        Origin::Project => "project",
        Origin::User => "user",
        Origin::Workstation => "workstation",
        Origin::Company => "company",
        Origin::Default => "default",
    }
}

fn get_properties(prj: &Project, a: &Args) -> Result<Value, String> {
    let obj = Object::parse(prj, a.req("object"))?;
    let f = a.str("filter").unwrap_or_default().to_lowercase();
    let list = properties::keys_of(prj, &obj, false, !a.flag("all"))
        .into_iter()
        .filter(|(k, d)| f.is_empty() || k.contains(&f) || d.title_of(k).to_lowercase().contains(&f))
        .map(|(k, d)| {
            json!({
                "key": k,
                "name": d.title_of(&k),
                "value": properties::get(prj, &obj, &k),
                // A quantity's value is in the SI unit named here (#1211).
                "unit": d.unit_group().map(|g| g.base().symbol),
                "display": properties::display(prj, &obj, &k),
                "origin": origin_key(properties::origin(prj, &obj, &k)),
                "overridden": properties::overridden(prj, &obj, &k),
                "inherited": properties::inherited(prj, &obj, &k),
                "unapplied": properties::unapplied(prj, &obj, &k),
                "levels": OverrideLevel::ALL.into_iter().filter(|l| d.allows(*l)).map(OverrideLevel::key).collect::<Vec<_>>(),
                "editable": d.settable() && d.class != ObjectClass::Part,
                "error": block_format::error(prj, &obj, &k),
            })
        });
    let function = properties::function_def(prj, &obj).map(|f| f.key.clone());
    Ok(json!({ "object": obj.title(prj), "function_definition": function, "properties": list.collect::<Vec<_>>() }))
}

fn set_properties(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let values: Map<String, Value> = a.value("values").and_then(Value::as_object).cloned().unwrap_or_default();
    let obj = Object::parse(prj, a.req("object"))?;
    let mut set = Map::new();
    for (k, v) in &values {
        let text = match v {
            Value::String(t) => t.clone(),
            Value::Null => String::new(),
            other => other.to_string(),
        };
        openecraft_core::tables::set_property(prj, &obj, k, &text)?;
        set.insert(k.clone(), Value::String(properties::get(prj, &obj, k)));
    }
    Ok(json!({ "object": obj.title(prj), "values": set }))
}

fn reset_property(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let obj = Object::parse(prj, a.req("object"))?;
    let mut reset = Map::new();
    for k in a.req("keys").split(',').map(str::trim).filter(|k| !k.is_empty()) {
        if properties::valid_key(prj, k).is_none() {
            return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown property: {}", k)));
        }
        if properties::stored(prj, &obj, k).is_some() {
            openecraft_core::tables::set_property(prj, &obj, k, "")?;
        }
        reset.insert(k.to_string(), Value::String(properties::get(prj, &obj, k)));
    }
    Ok(json!({ "object": obj.title(prj), "values": reset }))
}

fn remove_disallowed_values(prj: &mut Project) -> Result<Value, String> {
    let found: Vec<Value> = properties::disallowed_values(prj).into_iter().map(|(key, level, n)| json!({ "key": key, "level": level.key(), "count": n })).collect();
    let removed = properties::remove_disallowed_values(prj);
    Ok(json!({ "removed": removed, "values": found }))
}

fn freeze_property(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let obj = Object::parse(prj, a.req("object"))?;
    let mut frozen = Map::new();
    for k in a.req("keys").split(',').map(str::trim).filter(|k| !k.is_empty()) {
        let text = properties::freeze(prj, &obj, k)?;
        frozen.insert(k.to_string(), Value::String(text));
    }
    Ok(json!({ "object": obj.title(prj), "values": frozen }))
}

fn set_protection(prj: &mut Project, a: &Args) -> Result<Value, String> {
    use openecraft_core::model::protection::Source;
    let source = match a.str("source").unwrap_or("manual") {
        "manual" => Source::Manual,
        "automatic" => Source::Automatic,
        s => return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown source {} (use manual or automatic)", s))),
    };
    let obj = Object::parse(prj, a.req("object"))?;
    let (table, id) = match &obj {
        Object::Page(id) | Object::Function(id) => (&mut prj.protection.objects, *id),
        Object::Device(tag) => {
            let id = *prj.names.get(tag.as_str()).ok_or_else(|| tr_fmt!("No such object: {}", a.req("object")))?;
            (&mut prj.protection.devices, id)
        }
        _ => return Err(tr_fmt!("Only pages, functions and devices can be protected: {}", a.req("object"))),
    };
    if !a.flag("off") {
        // An automatic protection never takes the place of the user's (or of one of a newer version).
        match source {
            Source::Manual => _ = table.insert(id, source),
            _ => _ = table.entry(id).or_insert(source),
        }
    } else if source == Source::Manual || table.get(&id).is_none_or(|s| *s == source) {
        table.remove(&id);
    }
    let protected = table.contains_key(&id);
    Ok(json!({ "object": obj.title(prj), "protected": protected }))
}

fn set_project_defaults(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let values: Map<String, Value> = a.value("values").and_then(Value::as_object).cloned().unwrap_or_default();
    // A setting of this computer (`project.identity`) is refused as by `set_setting`; it
    // is named with the reason under `skipped`, the other values are set.
    let mut skipped = Vec::new();
    for (k, v) in &values {
        let text = match v {
            Value::String(t) => t.clone(),
            Value::Null => String::new(),
            other => other.to_string(),
        };
        let key = openecraft_core::settings::def(k).map_or(k.as_str(), |d| d.key.as_str());
        if let Err(reason) = openecraft_core::settings::check_project(key, &text) {
            skipped.push(json!({ "key": k, "reason": reason }));
            continue;
        }
        properties::set_project_default(prj, k, &text)?;
    }
    Ok(json!({ "defaults": si_values(prj, &prj.property_db.project_defaults), "skipped": skipped }))
}

/// Values of a map as the API gives them: a built-in quantity in SI, though the map keeps it in its unit (#1211).
fn si_values(prj: &Project, map: &std::collections::BTreeMap<String, String>) -> Map<String, Value> {
    map.iter().map(|(k, v)| (k.clone(), Value::String(properties::def(prj, k).map_or_else(|| v.clone(), |d| properties::from_map(d, v).into_owned())))).collect()
}

fn function_json(prj: &Project, d: &FunctionDef, used: usize) -> Value {
    json!({
        "key": d.key,
        "name": d.title(),
        "category": d.category.title(),
        "kind": format!("{:?}", d.kind),
        "letter": d.letter,
        "symbol": d.symbol,
        "pins": d.pins,
        "number": if d.builtin { functions::number(&d.key) } else { Some(d.number.as_str()).filter(|n| !n.is_empty()) },
        "scheme": d.scheme,
        "through": d.through_effective().0,
        "through_inherited": d.through_effective().1,
        "pass_potential": d.passes_potential(),
        "residual_release": functions::may_release_residual(d.kind) && functions::releases_residual(prj, d, &d.symbol),
        "defaults": si_values(prj, &d.defaults),
        "builtin": d.builtin,
        "used": used,
    })
}

fn list_functions(prj: &Project, a: &Args) -> Result<Value, String> {
    let usage = functions::usage(prj);
    let f = a.str("filter").unwrap_or_default().to_lowercase();
    let list = functions::all(prj)
        .filter(|d| f.is_empty() || d.key.contains(&f) || d.title().to_lowercase().contains(&f))
        .map(|d| function_json(prj, d, usage.get(&d.key).copied().unwrap_or(0)));
    Ok(Value::Array(list.collect()))
}

fn define_function(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let key = a.req("key").trim().to_string();
    let base = match a.str("from") {
        Some(from) => functions::get(prj, from).cloned().ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown function definition: {}", from)))?,
        None => functions::get(prj, &key).cloned().unwrap_or_else(|| FunctionDef { category: FnCategory::General, kind: FnKind::Generic, ..Default::default() }),
    };
    let mut d = FunctionDef { key: key.clone(), name: base.title(), builtin: false, ..base.clone() };
    // A copy under another key does not take the item number of its base: two would have it.
    if base.key != key {
        d.number.clear();
    }
    if let Some(v) = a.str("name") {
        d.name = v.into();
    }
    if let Some(v) = a.str("letter") {
        d.letter = v.into();
    }
    if let Some(v) = a.str("symbol") {
        d.symbol = v.into();
    }
    if let Some(v) = a.str("pins") {
        d.pins = crate::builtin::common::words(v).join(" ");
    }
    if let Some(v) = a.str("scheme") {
        d.scheme = match v.trim() {
            "" => String::new(),
            v => props::scheme(prj, v).map(|s| props::scheme_id(prj, s)).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown scheme: {}", v)))?,
        };
    }
    if let Some(v) = a.value("pass_potential") {
        d.pass_potential = v.as_bool();
    }
    // Without `through` the pairs of the base stay or follow the symbol (`functions::follow_through`).
    match a.str("through") {
        Some(v) if !v.trim().is_empty() && !d.declares_pairs() => {
            return Err(tr("Only meters, generic functions and functions that pass the potential on declare pairs of connection points").into());
        }
        Some(v) => d.through = Some(v.into()),
        None => functions::follow_through(&base, &mut d),
    }
    // Pairs the call sets are refused where they do not fit; pairs that stop fitting the
    // symbol or connection points the call sets are dropped; stored ones that no longer fit stay.
    if a.str("through").is_some() {
        d.through = functions::refit_through(&d, &functions::through_points(prj, &d))?;
    } else if a.str("symbol").is_some() || a.str("pins").is_some() {
        d.through = functions::refit_through(&d, &functions::through_points(prj, &d)).unwrap_or(Some(String::new()));
    }
    if let Some(v) = a.value("residual_release") {
        if v.as_bool() == Some(true) && !functions::may_release_residual(d.kind) {
            return Err(tr("Only circuit breakers have a residual current release of their own").into());
        }
        d.residual_release = v.as_bool();
    }
    if let Some(v) = a.str("description") {
        d.description = v.into();
    }
    if let Some(defaults) = a.value("defaults").and_then(Value::as_object) {
        for (k, v) in defaults {
            let text = v.as_str().map(String::from).unwrap_or_else(|| v.to_string());
            let pd = properties::valid_key(prj, k).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown property: {}", k)))?;
            if !text.trim().is_empty() && !pd.allows(OverrideLevel::Function) {
                return Err(tr_fmt!("{} cannot be changed for a function definition", pd.title()));
            }
            let text = pd.check(&text)?;
            if text.is_empty() {
                d.defaults.remove(k);
            } else {
                d.defaults.insert(k.clone(), properties::to_map(pd, &text));
            }
        }
    }
    functions::define(prj, d)?;
    Ok(function_json(prj, functions::get(prj, &key).unwrap(), 0))
}

fn remove_function(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let key = a.req("key");
    if !prj.property_db.functions.iter().any(|d| d.key == key) {
        return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No project function definition {}", key)));
    }
    let n = functions::remove(prj, key);
    Ok(json!({ "key": key, "symbols_reset": n }))
}

fn symbol_id(a: &Args) -> Result<u64, String> {
    a.int("id").and_then(|i| u64::try_from(i).ok()).ok_or_else(|| tr_fmt!("Missing parameter: {}", "id"))
}

fn assign_function(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let id = symbol_id(a)?;
    functions::assign(prj, id, a.req("function"))?;
    let (_, sym) = properties::find_symbol(prj, id).unwrap();
    let f = functions::of_symbol(prj, sym).map(|d| d.key.clone());
    let scheme = props::scheme(prj, &sym.scheme).map(|s| s.name.clone());
    Ok(json!({ "id": id, "function": f, "pins": sym.pins, "scheme": scheme, "scheme_id": sym.scheme }))
}

fn scheme_json(prj: &Project, sc: &Scheme, used: usize) -> Value {
    let entries: Vec<Value> = sc.entries.iter().map(|e| json!({ "key": e.key, "dx": e.offset.x, "dy": e.offset.y, "size": e.size, "name": e.name, "settings": placement::settings_json(e) })).collect();
    json!({ "id": props::scheme_id(prj, sc), "name": sc.name, "title": sc.title(), "builtin": sc.builtin, "entries": entries, "used": used, "pin_labels": sc.pin_labels, "contact_image": sc.contact_image })
}

fn list_unused_schemes(prj: &Project, _: &Args) -> Result<Value, String> {
    Ok(Value::Array(props::unused_schemes(prj).into_iter().map(|sc| scheme_json(prj, sc, 0)).collect()))
}

fn rename_scheme(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let name = props::scheme(prj, a.req("name").trim()).filter(|s| !s.builtin).map(|s| s.name.clone());
    let name = name.ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown scheme: {}", a.req("name"))))?;
    props::rename_scheme(prj, &name, a.req("new_name"))?;
    let used = prj.scheme_usage();
    let sc = props::scheme(prj, a.req("new_name").trim()).unwrap();
    Ok(scheme_json(prj, sc, used.get(&sc.name).copied().unwrap_or(0)))
}

fn names_of(text: &str) -> Vec<String> {
    text.split(',').map(str::trim).filter(|n| !n.is_empty()).map(String::from).collect()
}

fn arranged_kind(a: &Args) -> Result<ArrangedKind, String> {
    let t = a.req("target");
    ArrangedKind::from_key(t).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown value {} for {}", t, "target")))
}

fn settings_of(a: &Args) -> serde_json::Map<String, Value> {
    a.value("settings").and_then(Value::as_object).cloned().unwrap_or_default()
}

fn check_arranged(kind: ArrangedKind, args: &Args) -> Result<(), String> {
    if kind == ArrangedKind::ContactImage && args.value("angle").is_some() {
        return Err(tr("The contact image cannot be turned").into());
    }
    Ok(())
}

fn edit_schemes(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let names = names_of(a.str("schemes").unwrap_or_default());
    let target = a.str("target").map(str::trim).filter(|t| !t.is_empty() && *t != "properties");
    let target = target.map(|t| ArrangedKind::from_key(t).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown value {} for {}", t, "target")))).transpose()?;
    let remove = a.flag("remove");
    let settings = settings_of(a);
    let args = Args(&settings);
    let key = a.str("key").map(str::trim).filter(|k| !k.is_empty());
    if remove && target.is_none() {
        return Err(tr("Only the entries of pin_labels and contact_image can be removed").into());
    }
    if settings.is_empty() && !remove {
        return Err(tr("Give the settings to change").into());
    }
    // The settings are checked once before any scheme is touched.
    match target {
        None => placement::apply(&mut openecraft_core::model::PlacedProp::default(), &args)?,
        Some(kind) => {
            check_arranged(kind, &args)?;
            placement::apply_arranged(&mut Default::default(), &args)?
        }
    }
    let (changed, symbols) = props::edit_many(prj, &names, |sc| match target {
        None => {
            let before = sc.entries.clone();
            for e in sc.entries.iter_mut().filter(|e| key.is_none_or(|k| e.key == k)) {
                placement::apply(e, &args)?;
            }
            // A text is docked to another one of the same scheme, not to itself.
            for e in sc.entries.iter().zip(&before).filter(|(e, b)| e != b).map(|(e, _)| e) {
                if let Some(d) = &e.position.dock {
                    if d.to == e.key || !sc.entries.iter().any(|q| q.key == d.to) {
                        return Err(tr_fmt!("Property {} is not placed in scheme {}", d.to, sc.name));
                    }
                }
            }
            Ok(sc.entries != before)
        }
        Some(kind) => {
            let slot = if kind == ArrangedKind::PinLabels { &mut sc.pin_labels } else { &mut sc.contact_image };
            let before = slot.clone();
            if remove {
                *slot = None;
            } else {
                placement::apply_arranged(slot.get_or_insert_with(Default::default), &args)?;
            }
            Ok(*slot != before)
        }
    })?;
    Ok(json!({ "schemes": changed, "symbols": symbols }))
}

fn arrange_symbol_text(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let id = symbol_id(a)?;
    let kind = arranged_kind(a)?;
    let settings = settings_of(a);
    check_arranged(kind, &Args(&settings))?;
    let (pi, si) = prj
        .pages
        .iter()
        .enumerate()
        .find_map(|(pi, pg)| pg.symbols.iter().position(|x| x.id == id).map(|si| (pi, si)))
        .ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No symbol with id {}", id)))?;
    if !prj.pages[pi].is_editable() {
        return Err(not_editable(prj, pi));
    }
    let sym = &mut prj.pages[pi].symbols[si];
    let slot = if kind == ArrangedKind::PinLabels { &mut sym.pin_text } else { &mut sym.contact_text };
    if a.flag("remove") {
        *slot = None;
    } else {
        let mut at = slot.clone().unwrap_or_default();
        placement::apply_arranged(&mut at, &Args(&settings))?;
        *slot = Some(at);
    }
    Ok(json!({ "id": id, "target": kind.key(), "entry": slot }))
}

fn set_default_scheme(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let symbol = a.req("symbol").trim();
    let scheme = a.str("scheme").map(str::trim).unwrap_or_default();
    props::set_default(prj, symbol, scheme)?;
    Ok(json!({ "symbol": symbol, "scheme": scheme }))
}

fn list_schemes(prj: &Project, _: &Args) -> Result<Value, String> {
    let used = prj.scheme_usage();
    Ok(Value::Array(props::all_schemes(prj).map(|sc| scheme_json(prj, sc, used.get(&sc.name).copied().unwrap_or(0))).collect()))
}

fn save_scheme(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let symbols = prj.symbol_table();
    let id = symbol_id(a)?;
    let (_, sym) = properties::find_symbol(prj, id).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No symbol with id {}", id)))?;
    let scheme = props::capture(&symbols, sym, a.req("name"));
    let name = scheme.name.clone();
    props::define_scheme(prj, scheme)?;
    let sid = prj.library_id(props::KIND, &name);
    if let Some(sym) = prj.pages.iter_mut().flat_map(|p| p.symbols.iter_mut()).find(|x| x.id == id) {
        sym.scheme = sid;
    }
    Ok(scheme_json(prj, props::scheme(prj, &name).unwrap(), 1))
}

fn apply_scheme(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let name = a.req("name");
    let ids = a.ids("ids");
    let n = if ids.is_empty() {
        if props::scheme(prj, name).is_none() {
            return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown scheme: {}", name)));
        }
        props::reapply(prj, name)
    } else {
        props::apply_to(prj, name, &ids)?
    };
    Ok(json!({ "name": name, "symbols": n }))
}

fn place_property(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let symbols = prj.symbol_table();
    let id = symbol_id(a)?;
    let key = a.req("key").trim();
    if properties::valid_key(prj, key).is_none() {
        return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown property: {}", key)));
    }
    let (pi, si) = editable_symbol(prj, id)?;
    let sym = &prj.pages[pi].symbols[si];
    // A property placed already keeps its text and gets the settings named.
    let at = sym.props.iter().position(|pp| pp.key == key);
    let mut pp = match at {
        Some(i) => sym.props[i].clone(),
        None => {
            let mut probe = sym.clone();
            props::add(&symbols, &mut probe, key);
            probe.props.pop().unwrap()
        }
    };
    placement::apply(&mut pp, a)?;
    if let Some(d) = &pp.position.dock {
        if d.to == pp.key || !sym.props.iter().any(|q| q.key == d.to) {
            return Err(tr_fmt!("Property {} is not placed at symbol {}", d.to, id));
        }
    }
    let settings = placement::settings_json(&pp);
    let sym = &mut prj.pages[pi].symbols[si];
    let at = match at {
        Some(i) => {
            sym.props[i] = pp;
            i
        }
        None => {
            sym.props.push(pp);
            sym.props.len() - 1
        }
    };
    let sym = &prj.pages[pi].symbols[si];
    let text = props::text(prj, pi, sym, &sym.props[at]);
    Ok(json!({ "id": id, "key": key, "text": text, "placed": sym.props.len(), "settings": settings }))
}

fn remove_placed_property(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let id = symbol_id(a)?;
    let key = a.req("key").trim();
    let (pi, si) = editable_symbol(prj, id)?;
    let sym = &prj.pages[pi].symbols[si];
    if !sym.props.iter().any(|pp| pp.key == key) {
        return Err(tr_fmt!("Property {} is not placed at symbol {}", key, id));
    }
    // A text docked to the one removed would be left docked to nothing, which place_property refuses.
    let docked: Vec<&str> = sym.props.iter().filter(|pp| pp.key != key && pp.position.dock.as_ref().is_some_and(|d| d.to == key)).map(|pp| pp.key.as_str()).collect();
    if !docked.is_empty() {
        return Err(tr_fmt!("{} is docked to property {}: dock it elsewhere first", docked.join(", "), key));
    }
    let sym = &mut prj.pages[pi].symbols[si];
    let before = sym.props.len();
    sym.props.retain(|pp| pp.key != key);
    Ok(json!({ "id": id, "key": key, "removed": before - sym.props.len(), "placed": sym.props.len() }))
}

/// The page and the index of the symbol `id`, refused where it is missing or its page cannot change.
fn editable_symbol(prj: &Project, id: u64) -> Result<(usize, usize), String> {
    let (pi, si) = prj
        .pages
        .iter()
        .enumerate()
        .find_map(|(pi, pg)| pg.symbols.iter().position(|x| x.id == id).map(|si| (pi, si)))
        .ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No symbol with id {}", id)))?;
    if !prj.pages[pi].is_editable() {
        return Err(not_editable(prj, pi));
    }
    Ok((pi, si))
}

/// Runs `f` on the page of the symbol `id` alone (the whole project when there is none: `f` says so).
fn on_symbol_page(c: &mut Ctx, a: &Args, f: fn(&mut Project, &Args) -> Result<Value, String>) -> Result<Value, String> {
    let page = symbol_id(a).ok().and_then(|id| c.project().pages.iter().find(|pg| pg.symbols.iter().any(|s| s.id == id)).map(|pg| pg.id));
    match page {
        Some(pg) => c.on_pages(&[pg]).edit(|prj| f(prj, a)),
        None => c.edit(|prj| f(prj, a)),
    }
}

/// Why the symbols of page `pi` cannot change: a released page is refused with the pages the next revision unlocks.
fn not_editable(prj: &Project, pi: usize) -> String {
    match prj.pages[pi].locked {
        true => openecraft_core::model::released::Refusal::of(prj, [prj.pages[pi].id]).refuse(),
        false => tr("The page is released").into(),
    }
}

fn rename_cable(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let tag = a.req("cable");
    // By its id where cables share the tag: the cable of the id must carry it.
    let id = match a.int("id") {
        Some(id) => prj.cables.iter().find(|c| i64::try_from(c.id) == Ok(id) && c.tag == tag),
        None => prj.cable(tag),
    }
    .ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No cable {}", tag)))?
    .id;
    let changed = openecraft_core::ops::rename_project_cable(prj, id, a.req("tag"))?;
    Ok(json!({ "id": id, "tag": a.req("tag").trim(), "changed": changed }))
}

fn list_function_parts(prj: &Project, _: &Args) -> Result<Value, String> {
    let rows = prj.pages.iter().flat_map(|page| page.symbols.iter().filter(|s| !s.is_placement()).map(|s| {
        let object = Object::Function(s.id);
        let value = |key: &str| properties::get(prj, &object, key);
        json!({
            "symbol": s.id, "page": page.id, "tag": s.tag,
            "part_index": value("function.part_index"),
            "part_reference": s.values.get("function.part_number"),
            "part_number": value("part.number"),
            "manufacturer": value("function.manufacturer"),
            "selection_text": value("function.selection_text"),
            "supplementary": [value("function.supplementary[1]"), value("function.supplementary[2]"), value("function.supplementary[3]")],
        })
    }));
    Ok(Value::Array(rows.collect()))
}

#[cfg(test)]
mod tests;
