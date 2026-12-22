//! Bridge between `openecraft-codemode` and OpenECraft's command registry, `DynamicBatch`,
//! `Offer` allowlist and `compare::changes` diffing (roadmap 2.50, ADR 0018).

use crate::host::{Offer, ToolInfo};
use openecraft_api::builtin::devices;
use openecraft_api::output::{self, NoFiles};
use openecraft_api::params::{self, Args};
use openecraft_api::{coded, DynamicBatch, Effect, ErrorKind, Plugins};
use openecraft_codemode::{
    is_forbidden, BoaEngine, ChangeSummary, CommandBridge, CommandSpec, JsEngine, Limits, ProgramResult,
};
use openecraft_core::compare::changes::{self, ObjectChange};
use openecraft_core::model::Project;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// Maximum number of individual object changes serialized in a `dry_run` response.
pub const MAX_DIFF_ROWS: usize = 500;

/// Host-specific pre-call check (e.g. `OPENECRAFT_MCP_ROOT` path confinement or editor `names_file`) on the
/// in-flight project.
pub type ExtraCheck<'a> = dyn FnMut(&Project, &str, &mut Map<String, Value>) -> Result<(), String> + 'a;

/// Projects the host's tools into the visible `CommandSpec` list for JS and TypeScript generation,
/// excluding forbidden reentrant/session tools and anything outside `offer`.
pub fn command_specs(tools: &[ToolInfo], offer: &Offer) -> Vec<CommandSpec> {
    tools
        .iter()
        .filter(|t| !is_forbidden(&t.name) && offer.reaches(&t.name))
        .map(|t| CommandSpec { name: t.name.clone(), help: t.help.clone(), params: t.params.clone() })
        .collect()
}

/// Converts structured project diffs into bounded [`ChangeSummary`] rows plus the total count.
pub fn diff_summaries(before: &Project, after: &Project, limit: usize) -> (usize, Vec<ChangeSummary>) {
    let all: Vec<ObjectChange> = changes::changes(before, after);
    let total = all.len();
    let rows = all
        .into_iter()
        .take(limit)
        .map(|c| ChangeSummary {
            kind: c.kind.key().to_string(),
            object: c.object.to_string(),
            id: c.id,
            name: c.name,
            page: c.page,
            property: c.property,
            old: c.old,
            new: c.new,
        })
        .collect();
    (total, rows)
}

/// Single security and dispatch boundary for every `oec.<command>(args)` call inside JS.
struct CheckedBatchBridge<'a, 'b> {
    plugins: &'a Plugins,
    offer: &'a Offer,
    batch: &'a mut DynamicBatch<'b>,
    read_only: bool,
    extra_check: &'a mut ExtraCheck<'a>,
}

impl CommandBridge for CheckedBatchBridge<'_, '_> {
    fn call(&mut self, name: &str, mut args: Map<String, Value>) -> Result<Value, String> {
        if is_forbidden(name) {
            return Err(coded(ErrorKind::Refused, format!("{name} cannot be called inside run_code")));
        }
        if !self.offer.reaches(name) {
            return Err(coded(
                ErrorKind::Refused,
                format!("{name} is not among the tools this server offers (OPENECRAFT_MCP_TOOLS)"),
            ));
        }
        (self.extra_check)(self.batch.project(), name, &mut args)?;

        if let Some(t) = output::find(name) {
            params::check(t.params, &args)?;
            let eff = output::effect_of(t, &args);
            if self.read_only && eff != Effect::Read {
                return Err(coded(ErrorKind::Refused, format!("{name} cannot change the project in read-only mode")));
            }
            let plugins = self.plugins;
            if eff == Effect::Read {
                return self.batch.read(|prj| output::run(t, plugins, Some(prj), &Args(&args), &mut NoFiles));
            }
            return self.batch.step_change(self.plugins, t.name, |prj| output::run(t, plugins, Some(prj), &Args(&args), &mut NoFiles));
        }

        if let Some(t) = output::HOSTED.iter().find(|t| t.name == name) {
            params::check(t.params, &args)?;
            if self.read_only && t.effect != Effect::Read {
                return Err(coded(ErrorKind::Refused, format!("{name} cannot change the project in read-only mode")));
            }
            let a = Args(&args);
            return match t.name {
                "project_info" => {
                    let prj = self.batch.project();
                    let mut an = openecraft_core::analysis::Analysis::build(prj);
                    an.issues = self.plugins.check(prj, &an);
                    Ok(Value::Object(output::project_json(prj, &an.issues)))
                }
                "set_project_info" => {
                    let logo = a.str("logo").map(|_| None);
                    self.batch.step_change(self.plugins, t.name, |prj| output::set_project_info(prj, &a, logo.clone()).map(|_| Value::Null))
                }
                "assign_part" => {
                    let (prj, number) = (self.batch.project(), a.req("number"));
                    devices::check_tag(prj, a.req("tag"))?;
                    let part = devices::find_part(prj, number).ok_or_else(|| devices::unknown_part(Some(prj), number, None))?;
                    self.batch.step_change(self.plugins, t.name, |prj| devices::assign_part(prj, part.clone(), &a))
                }
                _ => Err(coded(ErrorKind::Refused, format!("{name} cannot be called inside run_code"))),
            };
        }

        let command = self
            .plugins
            .command(name)
            .ok_or_else(|| coded(ErrorKind::NotFound, format!("unknown command: {name}")))?;
        if self.read_only && command.effect != Effect::Read {
            return Err(coded(ErrorKind::Refused, format!("{name} cannot change the project in read-only mode")));
        }
        self.batch.step_command(self.plugins, command, &args)
    }
}

/// Evaluates `code` inside an open [`DynamicBatch`], returning `(json_result, should_apply)`.
/// Callers commit when `should_apply` is `true` and roll back when `false` (`dry_run`) or `Err`.
#[allow(clippy::too_many_arguments)]
pub fn run_in_batch(
    code: &str,
    dry_run: bool,
    plugins: &Plugins,
    tools: &[ToolInfo],
    offer: &Offer,
    batch: &mut DynamicBatch<'_>,
    read_only: bool,
    extra_check: &mut ExtraCheck<'_>,
    cancelled: &(dyn Fn() -> bool + Sync),
) -> Result<(Value, bool), String> {
    let before = batch.project().clone();
    let specs = command_specs(tools, offer);
    let mut bridge = CheckedBatchBridge { plugins, offer, batch, read_only, extra_check };
    let out = BoaEngine
        .eval(code, &specs, &mut bridge, &Limits::default(), cancelled)
        .map_err(|e| e.into_coded())?;

    let (changes_count, changes) = if dry_run {
        diff_summaries(&before, batch.project(), MAX_DIFF_ROWS)
    } else {
        let count = changes::changes(&before, batch.project()).len();
        (count, Vec::new())
    };
    let applied = !dry_run && batch.made();
    let res = ProgramResult {
        result: out.result,
        logs: out.logs,
        calls: out.calls,
        applied,
        dry_run,
        changes_count,
        changes,
    };
    let value = serde_json::to_value(&res).map_err(|e| e.to_string())?;
    Ok((value, !dry_run))
}

/// Evaluates `code` directly against a standalone `Project` (used by `impl Workspace for Project`
/// and browser Web Worker jobs), using a temporary `History` so `DynamicBatch` semantics stay identical.
#[allow(clippy::too_many_arguments)]
pub fn run_on_project(
    code: &str,
    dry_run: bool,
    plugins: &Plugins,
    tools: &[ToolInfo],
    offer: &Offer,
    prj: &mut Project,
    read_only: bool,
    extra_check: &mut ExtraCheck<'_>,
    cancelled: &(dyn Fn() -> bool + Sync),
) -> Result<Value, String> {
    let mut history = openecraft_core::history::History::new(prj);
    let mut batch = DynamicBatch::begin(&mut history, prj, openecraft_core::engine::Origin::Mcp, true, true);
    match run_in_batch(code, dry_run, plugins, tools, offer, &mut batch, read_only, extra_check, cancelled) {
        Ok((value, true)) => {
            batch.commit(output::RUN_CODE.name);
            Ok(value)
        }
        Ok((value, false)) => {
            batch.rollback();
            Ok(value)
        }
        Err(e) => {
            batch.rollback();
            Err(e)
        }
    }
}

#[derive(Serialize, Deserialize)]
struct WorkerRequest {
    project: Project,
    code: String,
    #[serde(default)]
    dry_run: bool,
    #[serde(default)]
    read_only: bool,
    #[serde(default)]
    allowed_tools: Vec<String>,
    #[serde(default)]
    restricted: bool,
}

#[derive(Serialize, Deserialize)]
struct WorkerResponse {
    result: Value,
    project: Option<Project>,
}

/// Named remote job for executing `run_code` inside a browser Web Worker (`openecraft_jobs::remote`).
pub fn worker_job_kind() -> openecraft_jobs::remote::Kind {
    openecraft_jobs::remote::Kind { name: "run_code", run: run_worker_job }
}

fn run_worker_job(input: &str) -> Result<String, String> {
    let mut req: WorkerRequest = serde_json::from_str(input).map_err(|e| format!("invalid run_code worker input: {e}"))?;
    let mut plugins = Plugins::default();
    for p in openecraft_api::builtin::plugins() {
        let _ = plugins.add(p.as_ref(), openecraft_api::Origin::BuiltIn);
    }
    let tools = crate::host::project_tools(&plugins);
    let offer = if req.restricted { Offer::new(req.allowed_tools) } else { Offer::listing(req.allowed_tools) };
    let mut no_files = |_: &Project, name: &str, args: &mut Map<String, Value>| -> Result<(), String> {
        if crate::host::names_file(name, args) {
            return Err(coded(ErrorKind::Refused, format!("{name} cannot access files in the browser")));
        }
        Ok(())
    };
    let result = run_on_project(&req.code, req.dry_run, &plugins, &tools, &offer, &mut req.project, req.read_only, &mut no_files, &|| false)?;
    let resp = WorkerResponse { result, project: (!req.dry_run).then_some(req.project) };
    serde_json::to_string(&resp).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests;
