//! Terminal strip commands: list strips, show a strip with its terminals, levels,
//! jumpers and accessories, change terminals (level, jumper), jumper kinds, spare
//! terminals and the order.

use crate::builtin::common::{int_in};
use crate::params::{optional, param, Args, Kind};
use crate::{Ctx, Info, Plugin, Registry};
use super::{add_ctx_commands, info, CtxSpec};
use openecraft_core::analysis::Analysis;
use openecraft_core::model::{JumperKind, Project};
use openecraft_core::panel;
use openecraft_core::strips::{self, ElementKind};
use openecraft_i18n::{tr_const, tr_fmt};
use serde_json::{json, Value};

pub struct Terminals;

impl Plugin for Terminals {
    fn info(&self) -> Info {
        info("terminals", tr_const!("Terminal strips"), tr_const!("Terminal order, levels, jumpers, spare terminals and accessories"))
    }

    fn register(&self, reg: &mut Registry) -> Result<(), String> {
        add_ctx_commands(reg, CTX_COMMANDS)
    }
}

const STRIP: crate::params::Param = param("strip", Kind::Str, tr_const!("Tag of the terminal strip, e.g. -X1"));

/// The commands of the area, run through a [`Ctx`]: those that read take `ctx.project()`, the
/// others change the project as typed ops.
pub static CTX_COMMANDS: &[CtxSpec] = &[
    CtxSpec {
        name: "list_strips",
        help: tr_const!("Lists the terminal strips with their number of terminals and length on the rail"),
        params: &[],
        run: |c, a| list_strips(c.project(), a),
    },
    CtxSpec {
        name: "add_strip",
        help: tr_const!("Adds a terminal strip without terminals; spare terminals are added to it with add_spare_terminal"),
        params: &[STRIP],
        run: |c, a| c.edit(|p| add_strip(p, a)),
    },
    CtxSpec {
        name: "add_spare_terminal",
        help: tr_const!("Adds a spare terminal at the end of a strip and returns its designation; the Strips / plugs navigator places it into a page"),
        params: &[STRIP],
        run: |c, a| c.edit(|p| add_spare_terminal(p, a)),
    },
    CtxSpec {
        name: "get_strip",
        help: tr_const!("Shows a terminal strip: terminals in strip order with level, jumper and targets, the blocks on the rail and the jumpers"),
        params: &[STRIP],
        run: |c, a| get_strip(c.project(), a),
    },
    CtxSpec {
        name: "set_terminal",
        help: tr_const!("Sets the level (multi-level terminals) or jumper number of a terminal"),
        params: &[
            STRIP,
            param("terminal", Kind::Str, tr_const!("Terminal designation, or the key of a terminal on a level set on its symbol (3@2)")),
            optional("id", Kind::Int, tr_const!("Id of one terminal symbol (see get_strip): its level is set on that symbol alone, so terminals with the same designation on several levels can differ; a jumper belongs to the key of the terminal (designation@level)")),
            optional("level", Kind::Int, tr_const!("Level of a multi-level terminal (1 = bottom); upper levels sit on the block of the terminal before; with id, or for a designation with levels on its symbols, it is the level of the symbol, on the block of its own designation")),
            optional("jumper", Kind::Int, tr_const!("Jumper number as get_strip shows it: the terminal joins that jumper, another number begins one; 0 takes it off its jumper")),
        ],
        run: set_terminal,
    },
    CtxSpec {
        name: "set_jumper_kind",
        help: tr_const!("Sets how the terminals of a jumper are bridged"),
        params: &[STRIP, param("jumper", Kind::Int, tr_const!("Jumper number")), param("kind", Kind::Str, tr_const!("plug_in, saddle, wire, busbar or level (joins the levels of one block)"))],
        run: set_jumper_kind,
    },
    CtxSpec {
        name: "set_strip",
        help: tr_const!("Sets the spare terminals of a strip and whether its accessories are added automatically"),
        params: &[
            STRIP,
            optional("spares", Kind::Int, tr_const!("Spare terminals at the end of the strip")),
            optional("automatic_accessories", Kind::Bool, tr_const!("End brackets and end plates from the tech data of the terminal parts")),
            optional("order", Kind::Str, tr_const!("Terminal designations in strip order, separated by commas")),
            optional("pe_rail", Kind::Bool, tr_const!("The PE terminals contact the mounting rail: connected with each other and with those of the other such strips of the board")),
            optional("same_number", Kind::Bool, tr_const!("Feed-through terminals: the wires on both sides of a terminal get the same wire number when the connections are numbered")),
        ],
        run: set_strip,
    },
    CtxSpec {
        name: "move_terminal",
        help: tr_const!("Moves a terminal before another terminal of its strip; in a strip with levels on its symbols the whole block moves; nothing is renumbered"),
        params: &[
            STRIP,
            param("terminal", Kind::Str, tr_const!("Terminal designation, or the key of a terminal on a level set on its symbol (3@2)")),
            optional("before", Kind::Str, tr_const!("Terminal designation to put it before; without it: at the end")),
        ],
        run: move_terminal,
    },
    CtxSpec {
        name: "renumber_strip",
        help: tr_const!("Numbers the terminals of a strip 1 … n in strip order; non-numeric designations such as PE stay"),
        params: &[STRIP],
        run: renumber_strip,
    },
    CtxSpec {
        name: "renumber_jumpers",
        help: tr_const!("Changes nothing: jumper numbers follow the strip order by themselves (kept for older scripts)"),
        params: &[STRIP],
        run: |c, a| c.edit(|p| renumber_jumpers(p, a)),
    },
];

fn add_strip(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let tag = openecraft_core::ops::add_strip(prj, a.req("strip"))?;
    Ok(json!({ "strip": tag }))
}

fn add_spare_terminal(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let strip = strip_tag(prj, a);
    let label = panel::refitting(prj, &strip, |prj| strips::add_spare(prj, &strip))?;
    Ok(json!({ "strip": strip, "terminal": label, "spares": prj.strips[&strip].spares }))
}

fn kind_code(k: JumperKind) -> &'static str {
    k.code()
}

/// The strip the parameter `strip` names: a stored tag as it is (one with blanks around it, as an old file or an
/// import may keep it), else the trimmed one.
fn strip_tag(prj: &Project, a: &Args) -> String {
    let raw = a.req("strip");
    if strips::strip_tags(prj).iter().any(|t| t == raw) { raw.to_string() } else { raw.trim().to_string() }
}

fn existing(prj: &Project, strip: &str) -> Result<(), String> {
    if strips::strip_tags(prj).iter().any(|t| t == strip) {
        Ok(())
    } else {
        Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No terminal strip {}", strip)))
    }
}

fn list_strips(prj: &Project, _: &Args) -> Result<Value, String> {
    let list: Vec<Value> = strips::strip_tags(prj)
        .into_iter()
        .map(|tag| {
            let layout = strips::strip_layout(prj, &tag);
            let terminals = strips::terminals(prj, &tag).len();
            json!({ "strip": tag, "terminals": terminals, "blocks": layout.iter().filter(|e| matches!(e.kind, ElementKind::Terminal(_) | ElementKind::Spare(_))).count(), "length_mm": layout.iter().map(|e| e.width).sum::<f32>() })
        })
        .collect();
    Ok(Value::Array(list))
}

fn get_strip(prj: &Project, a: &Args) -> Result<Value, String> {
    let strip = &strip_tag(prj, a);
    existing(prj, strip)?;
    let an = Analysis::build(prj);
    let terminals: Vec<Value> = strips::rows(prj, strip, &an.netlist, &an.open)
        .into_iter()
        .map(|r| {
            json!({
                "terminal": r.label, "id": r.terminal.as_ref().map(|t| t.id), "key": r.terminal.as_ref().map(|t| t.key.clone()), "level": r.level, "jumper": r.jumper, "spare": r.terminal.is_none(), "external": r.external,
                "internal": r.internal, "potential": r.potential, "location": r.location, "function_text": r.function_text
            })
        })
        .collect();
    let layout = strips::strip_layout(prj, strip);
    // The blocks on the rail by the keys of their terminals, bottom level first.
    let blocks: Vec<Vec<&str>> = layout.iter().filter(|e| matches!(e.kind, ElementKind::Terminal(_) | ElementKind::Spare(_))).map(|e| e.designations()).collect();
    let rail: Vec<Value> = layout
        .iter()
        .map(|e| {
            let kind = match &e.kind {
                ElementKind::Terminal(_) => "terminal",
                ElementKind::Spare(_) => "spare",
                ElementKind::EndBracket => "end_bracket",
                ElementKind::EndPlate => "end_plate",
            };
            let block = matches!(e.kind, ElementKind::Terminal(_) | ElementKind::Spare(_)).then(|| e.kind.title());
            json!({ "kind": kind, "block": block, "terminals": e.designations(), "part": e.part, "width_mm": e.width })
        })
        .collect();
    let jumpers: Vec<Value> = strips::strip_jumpers(prj, strip)
        .into_iter()
        .map(|j| {
            json!({
                "number": j.number, "kind": kind_code(j.kind), "level": j.level, "part": j.part, "length": j.length_text(), "span": j.span,
                "broken": j.broken, "problem": j.problem_text(strip)
            })
        })
        .collect();
    // The links of the jumpers by the keys of the terminals they join; a lone one names its terminal twice.
    let list = strips::terminals(prj, strip);
    let key = |id: u64| list.iter().find(|t| t.id == id).map(|t| t.key.as_str());
    let links: Vec<Value> = prj.strips.get(strip).map(|d| d.links.iter().map(|l| json!({ "a": key(l.a.symbol), "b": key(l.b.symbol), "kind": kind_code(l.kind) })).collect()).unwrap_or_default();
    let problems = strips::level_problems(prj, strip);
    let pe_rail = prj.strips.get(strip).is_some_and(|d| d.pe_rail);
    let same_number = prj.strips.get(strip).is_some_and(|d| d.same_number);
    Ok(json!({ "strip": strip, "terminals": terminals, "rail": rail, "blocks": blocks, "jumpers": jumpers, "jumper_links": links, "level_problems": problems, "pe_rail": pe_rail, "same_number": same_number }))
}

fn set_terminal(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let strip = strip_tag(prj, a);
        let terminal = a.req("terminal").trim().to_string();
        let id = a.int("id").map(|v| v as u64);
        let list = strips::terminals(prj, &strip);
        // Given the symbol, by its designation or key; else by the key of a terminal.
        let found = list.iter().find(|t| match id {
            Some(id) => t.id == id && (t.label == terminal || t.key == terminal),
            None => t.key == terminal,
        });
        let Some(found) = found.cloned() else {
            return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No terminal {} on strip {}", terminal, strip)));
        };
        let (level, jumper) = (int_in(a, "level", 1, 9)?, int_in(a, "jumper", 0, u32::MAX.into())?);
        // The level of the symbol given by its id, else of all symbols of the key; an upper
        // level puts them on a block (`strips::set_symbol_level`). Jumpers belong to the key of
        // the terminal.
        panel::refitting(prj, &strip, |prj| {
            if let Some(l) = level {
                if id.is_some() {
                    strips::set_symbol_level(prj, &strip, found.page, found.sym, l as u8)?;
                } else {
                    strips::set_key_level(prj, &strip, &found.key, l as u8)?;
                }
            }
            // The jumper goes to the key after the change of level.
            let key = prj.terminal_key(&prj.pages[found.page].symbols[found.sym]);
            if let Some(j) = jumper {
                strips::set_jumper(prj, &strip, &key, j as u32);
            }
            Ok::<(), String>(())
        })?;
        get_strip(prj, a)
    })
}

/// The jumper kind named `text`.
fn jumper_kind(text: &str) -> Result<JumperKind, String> {
    let name = text.trim().to_ascii_lowercase();
    let code = if name == "plugin" { "plug_in" } else { name.as_str() };
    JumperKind::from_code(code).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown jumper kind: {}", name)))
}

fn set_jumper_kind(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let strip = strip_tag(prj, a);
        existing(prj, &strip)?;
        let number = int_in(a, "jumper", 0, u32::MAX.into())?.unwrap_or_default() as u32;
        let kind = jumper_kind(a.req("kind"))?;
        strips::set_jumper_kind(prj, &strip, number, kind).map_err(|e| crate::coded(crate::ErrorKind::NotFound, e))?;
        get_strip(prj, a)
    })
}

fn set_strip(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let strip = strip_tag(prj, a);
        existing(prj, &strip)?;
        let labels: Vec<String> = strips::terminals(prj, &strip).into_iter().map(|t| t.label).collect();
        let spares = int_in(a, "spares", 0, i64::from(strips::MAX_SPARES))?;
        let order: Option<Vec<String>> = a.str("order").map(|o| o.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect());
        if let Some(unknown) = order.iter().flatten().find(|o| !labels.contains(o)) {
            return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No terminal {} on strip {}", unknown, a.req("strip"))));
        }
        // Spare terminals and a new order change the blocks of the strip, which a placed strip
        // follows; accessories leave it as long as it is.
        if let Some(n) = spares {
            panel::refitting(prj, &strip, |prj| prj.strips.entry(strip.clone()).or_default().spares = n as u32);
        }
        let data = prj.strips.entry(strip.clone()).or_default();
        if let Some(auto) = a.value("automatic_accessories").and_then(Value::as_bool) {
            data.manual_accessories = !auto;
        }
        if let Some(rail) = a.value("pe_rail").and_then(Value::as_bool) {
            data.pe_rail = rail;
        }
        if let Some(same) = a.value("same_number").and_then(Value::as_bool) {
            data.same_number = same;
        }
        if let Some(order) = order {
            panel::refitting(prj, &strip, |prj| strips::set_order(prj, &strip, &order));
        }
        get_strip(prj, a)
    })
}

fn move_terminal(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let strip = strip_tag(prj, a);
        existing(prj, &strip)?;
        // As written: an empty designation is one; without `before` the end.
        panel::refitting(prj, &strip, |prj| strips::move_before(prj, &strip, a.req("terminal"), a.str("before")))?;
        get_strip(prj, a)
    })
}

fn renumber_strip(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let strip = strip_tag(prj, a);
        existing(prj, &strip)?;
        let n = panel::refitting(prj, &strip, |prj| strips::renumber(prj, &strip));
        let mut out = get_strip(prj, a)?;
        out["renumbered"] = json!(n);
        Ok(out)
    })
}

fn renumber_jumpers(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let strip = strip_tag(prj, a);
    existing(prj, &strip)?;
    let n = strips::renumber_jumpers(prj, &strip);
    let mut out = get_strip(prj, a)?;
    out["renumbered"] = json!(n);
    Ok(out)
}

#[cfg(test)]
mod tests;
