//! Project language commands: source and target languages of the project texts and the
//! translation dictionary. Output per language: `export` with `language`.

use crate::params::{optional, param, Args, Kind};
use crate::{Ctx, Info, Plugin, Registry, Translator};
use super::{add_ctx_commands, info, CtxSpec};
use openecraft_core::model::Project;
use openecraft_core::translation::{self, normalize_code};
use openecraft_i18n::{tr, tr_const, tr_fmt};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

/// The command that sends the open lines to a translator: a front end with a window runs it beside the window.
pub const MACHINE_TRANSLATE: &str = "machine_translate";

/// The translators of the enabled plugins of a host, kept current by `Plugins`.
pub type Translators = Arc<RwLock<Vec<Translator>>>;

pub struct Languages {
    translators: Translators,
}

impl Languages {
    pub fn new(translators: Translators) -> Languages {
        Languages { translators }
    }
}

impl Plugin for Languages {
    fn info(&self) -> Info {
        info("languages", tr_const!("Languages"), tr_const!("Project languages, dictionary and translations"))
    }

    fn register(&self, reg: &mut Registry) -> Result<(), String> {
        add_ctx_commands(reg, CTX_COMMANDS)?;
        let t = self.translators.clone();
        reg.command_ctx(
            MACHINE_TRANSLATE,
            tr_const!("Sends the lines of the project texts without a translation into a language to a translator of a plugin and fills its answers, marked as machine-made"),
            vec![
                param("language", Kind::Str, tr_const!("Target language code")),
                optional("translator", Kind::Str, tr_const!("Name of the translator; empty: the first one")),
            ],
            move |c, a| {
                // The lock is not held while the translator works.
                let list = t.read().map(|l| l.clone()).unwrap_or_default();
                machine_translate(c, a, &list)
            },
        );
        Ok(())
    }
}

/// The commands of the area, run through a [`Ctx`]: those that read take `ctx.project()`, the
/// others change the project as typed ops.
pub static CTX_COMMANDS: &[CtxSpec] = &[
    CtxSpec {
        name: "list_project_languages",
        help: tr_const!("Lists the source and target languages of the project texts with the number of untranslated lines"),
        params: &[],
        run: |c, a| list_languages(c.project(), a),
    },
    CtxSpec {
        name: "list_dictionary",
        help: tr_const!("Lists the translation dictionary of the project texts (source line and translations)"),
        params: &[
            optional("missing", Kind::Str, tr_const!("Only lines without a translation into this language")),
            optional("query", Kind::Str, tr_const!("Text in the line or a translation")),
            optional("machine", Kind::Str, tr_const!("Only lines with a machine-made translation into this language")),
        ],
        run: |c, a| list_dictionary(c.project(), a),
    },
    CtxSpec {
        name: "missing_words",
        help: tr_const!("Lists the lines of the project texts without a translation, for each target language, with the places they are used"),
        params: &[optional("language", Kind::Str, tr_const!("Target language code"))],
        run: |c, a| missing_words(c.project(), a),
    },
    CtxSpec {
        name: "suggest_translations",
        help: tr_const!("Lists the lines of the project and system dictionaries that match a typed text, with their translations into the target languages"),
        params: &[
            param("text", Kind::Str, tr_const!("Typed text")),
            optional("limit", Kind::Int, tr_const!("Most lines to list (default 10)")),
        ],
        run: |c, a| suggest(c.project(), a),
    },
    CtxSpec {
        name: "take_system_translations",
        help: tr_const!("Copies the translations of the system dictionary into the project dictionary for the lines missing in a target language"),
        params: &[],
        run: |c, _| c.edit(|prj| {
            let taken = translation::take_system(prj);
            let mut v = list(prj)?;
            v["taken"] = taken.into();
            Ok(v)
        }),
    },
    CtxSpec {
        name: "fill_translations",
        help: tr_const!("Fills lines of the project texts without a translation with the translations of a machine (an agent or a translation service), marked as machine-made until a person sets them"),
        params: &[
            param("language", Kind::Str, tr_const!("Target language code")),
            param("translations", Kind::Object, tr_const!("Translations by line in the source language")),
        ],
        run: fill_translations,
    },
    CtxSpec {
        name: "set_project_languages",
        help: tr_const!("Sets the source language of the project texts and the target languages (ISO 639-1 codes)"),
        params: &[
            optional("source", Kind::Str, tr_const!("Language the project texts are written in, e.g. en")),
            optional("targets", Kind::Str, tr_const!("Target languages separated by commas or blanks, e.g. de, fr")),
        ],
        run: set_languages,
    },
    CtxSpec {
        name: "set_translation",
        help: tr_const!("Sets the translation of a line of the project texts (empty removes it)"),
        params: &[
            param("text", Kind::Str, tr_const!("Line in the source language")),
            param("language", Kind::Str, tr_const!("Target language code")),
            param("translation", Kind::Str, tr_const!("Translated line")),
        ],
        run: set_translation,
    },
    CtxSpec {
        name: "collect_texts",
        help: tr_const!("Adds all lines of the project texts to the dictionary, optionally removing entries no longer used"),
        params: &[optional("remove_unused", Kind::Bool, tr_const!("Also remove entries the project no longer uses"))],
        run: collect_texts,
    },
];

fn code(raw: &str) -> Result<String, String> {
    normalize_code(raw).ok_or_else(|| tr_fmt!("Not a language code: {}", raw))
}

pub fn list(prj: &Project) -> Result<Value, String> {
    let targets: Vec<Value> = prj
        .languages
        .targets
        .iter()
        .map(|l| json!({ "code": l, "untranslated": translation::missing(prj, l).len() }))
        .collect();
    Ok(json!({ "source": prj.languages.source, "targets": targets, "dictionary_entries": prj.languages.dictionary.len() }))
}

fn list_languages(prj: &Project, _: &Args) -> Result<Value, String> {
    list(prj)
}

fn set_languages(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let source = a.str("source").map(code).transpose()?;
        let targets = a.str("targets").map(|t| crate::builtin::common::words(t).into_iter().map(code).collect::<Result<Vec<_>, _>>()).transpose()?;
        if let Some(src) = source {
            prj.languages.source = src;
        }
        if let Some(mut t) = targets {
            t.dedup();
            prj.languages.targets = t;
        }
        let src = prj.languages.source.clone();
        prj.languages.targets.retain(|l| *l != src);
        list(prj)
    })
}

fn list_dictionary(prj: &Project, a: &Args) -> Result<Value, String> {
    let missing = a.str("missing").map(code).transpose()?;
    let machine = a.str("machine").map(code).transpose()?;
    let query = a.str("query").unwrap_or_default().to_lowercase();
    let entries: Vec<Value> = prj
        .languages
        .dictionary
        .iter()
        .filter(|(line, t)| query.is_empty() || line.to_lowercase().contains(&query) || t.values().any(|v| v.to_lowercase().contains(&query)))
        .filter(|(line, _)| missing.as_ref().is_none_or(|l| prj.languages.lookup(line, l).is_none()))
        .filter(|(line, _)| machine.as_ref().is_none_or(|l| prj.languages.is_machine(line, l)))
        .map(|(line, t)| {
            let translations: Map<String, Value> = t.iter().map(|(k, v)| (k.clone(), Value::String(v.clone()))).collect();
            let made: Vec<&String> = prj.languages.machine.get(line).into_iter().flatten().collect();
            json!({ "text": line, "translations": translations, "machine": made })
        })
        .collect();
    Ok(Value::Array(entries))
}

fn suggest(prj: &Project, a: &Args) -> Result<Value, String> {
    let limit = usize::try_from(a.int("limit").unwrap_or(10)).unwrap_or(0);
    Ok(Value::Array(
        translation::suggestions(prj, a.req("text"), limit)
            .into_iter()
            .map(|s| json!({ "text": s.text, "translations": s.translations, "system": s.system }))
            .collect(),
    ))
}

/// The missing-word query of each target language (or of `language`).
fn missing_words(prj: &Project, a: &Args) -> Result<Value, String> {
    let only = a.str("language").map(code).transpose()?;
    let langs = prj.languages.targets.iter().filter(|l| only.as_ref().is_none_or(|o| o == *l));
    Ok(Value::Array(
        langs
            .map(|l| {
                let words: Vec<Value> = translation::missing_words(prj, l)
                    .into_iter()
                    .map(|m| json!({ "text": m.text, "system": m.system, "places": m.places.iter().map(|p| json!({ "kind": p.kind, "page": p.page, "object": p.object, "field": p.field })).collect::<Vec<_>>() }))
                    .collect();
                json!({ "language": l, "words": words })
            })
            .collect(),
    ))
}

fn set_translation(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let lang = code(a.req("language"))?;
        if lang == prj.languages.source {
            return Err(tr_fmt!("{} is the source language", lang));
        }
        if !prj.languages.targets.contains(&lang) {
            prj.languages.targets.push(lang.clone());
        }
        translation::set(prj, a.req("text"), &lang, a.req("translation"));
        list(prj)
    })
}

fn fill_translations(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    let lang = code(a.req("language"))?;
    let bad = || tr("The translations are an object of lines and texts").to_string();
    let mut made = std::collections::BTreeMap::new();
    for (line, t) in a.value("translations").and_then(Value::as_object).ok_or_else(bad)? {
        made.insert(line.clone(), t.as_str().ok_or_else(bad)?.to_string());
    }
    fill(ctx, &lang, &made)
}

/// Fills `made` into `lang` as one step: the answer of `list` with how many lines were filled and skipped.
fn fill(ctx: &mut Ctx, lang: &str, made: &BTreeMap<String, String>) -> Result<Value, String> {
    ctx.edit(|prj| {
        if lang == prj.languages.source {
            return Err(tr_fmt!("{} is the source language", lang));
        }
        if !prj.languages.targets.iter().any(|t| t == lang) {
            prj.languages.targets.push(lang.to_string());
        }
        let (filled, skipped) = translation::fill(prj, lang, made);
        let mut v = list(prj)?;
        v["filled"] = filled.into();
        v["skipped"] = skipped.into();
        Ok(v)
    })
}

/// The translator `name` of `list`, or the first one.
pub fn translator<'a>(list: &'a [Translator], name: Option<&str>) -> Result<&'a Translator, String> {
    match name.filter(|n| !n.is_empty()) {
        Some(n) => list.iter().find(|t| t.name == n).ok_or_else(|| tr_fmt!("Unknown translator: {}", n)),
        None => list.first().ok_or_else(|| tr("No plugin offers a translator").to_string()),
    }
}

fn machine_translate(ctx: &mut Ctx, a: &Args, list: &[Translator]) -> Result<Value, String> {
    let lang = code(a.req("language"))?;
    let t = translator(list, a.str("translator"))?;
    let prj = ctx.project();
    if lang == prj.languages.source {
        return Err(tr_fmt!("{} is the source language", lang));
    }
    let lines = translation::missing(prj, &lang);
    let made = if lines.is_empty() { BTreeMap::new() } else { t.translate(&lines, &prj.languages.source, &lang)? };
    let mut v = fill(ctx, &lang, &made)?;
    v["translator"] = t.name.clone().into();
    Ok(v)
}

fn collect_texts(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let added = translation::collect(prj);
        let removed = if a.flag("remove_unused") { translation::remove_unused(prj) } else { 0 };
        let mut v = list(prj)?;
        v["added"] = added.into();
        v["removed"] = removed.into();
        Ok(v)
    })
}

#[cfg(test)]
mod tests;
