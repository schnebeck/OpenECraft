//! The jobs of a simulation with a PLC outside ([`super::Simulator`]): they wait for the
//! PLC on a thread beside the window and hold the shared state only while the circuit
//! moves, so that a PLC that answers slowly or not at all never holds up the window.

use super::{recording, Opening, PlayFrom, PlayedLinked, PlcStatus, Shared};
use openecraft_api::builtin::simulation::open_link;
use openecraft_core::model::simulation::Step;
use openecraft_core::simulation::plc::{Mode, PlcError, ScanRequest};
use openecraft_core::simulation::scenario;
use openecraft_core::simulation::trace::{Recorder, Signal};
use openecraft_i18n::tr;
use openecraft_jobs::Ctx;
use serde_json::{Map, Value};
use std::time::{Duration, Instant};

/// How long the job rests at its target before it looks again, unless the window wakes it.
const IDLE: Duration = Duration::from_millis(50);

/// Drives the run with the PLC outside: up to the target the window sets, one exchange
/// with the PLC per cycle, until it is cancelled or the PLC stops. The link ends with the
/// job, on its thread.
pub(crate) fn drive(shared: &Shared, opening: Opening, args: &Map<String, Value>, ctx: &Ctx) {
    let mut link = match opening {
        Opening::Linked(link) => link,
        Opening::Open(open, setup) => match open_link(open.as_ref(), &setup, args) {
            Ok(link) => link,
            Err(e) => {
                shared.lock().stop_plc(e);
                ctx.progress(1.0, "");
                return;
            }
        },
    };
    {
        let mut state = shared.lock();
        state.plc.status = PlcStatus::Running;
        state.plc.missing = link.missing();
    }
    ctx.progress(0.0, "");
    while !ctx.cancelled() {
        let request = {
            let mut state = shared.lock();
            let target = state.target;
            match state.advance_to(target) {
                Some(request) => {
                    state.asked = Some(Instant::now());
                    request
                }
                None => {
                    if !state.run.as_ref().is_some_and(|r| r.plc().running()) {
                        return;
                    }
                    drop(shared.wake.wait_timeout(state, IDLE));
                    continue;
                }
            }
        };
        let started = Instant::now();
        let outputs = link.scan(&request);
        let took = started.elapsed().as_secs_f64() * 1000.0;
        if ctx.cancelled() {
            return;
        }
        {
            let mut state = shared.lock();
            state.asked = None;
            let mean = state.plc.round_trip_ms;
            state.plc.round_trip_ms = if mean == 0.0 { took } else { mean * 0.9 + took * 0.1 };
            if let Err(e) = &outputs {
                state.plc.status = PlcStatus::Stopped(e.message.clone());
            }
            state.complete(outputs);
        }
        ctx.progress(0.0, "");
    }
}

/// Plays the steps of a scenario with the PLC outside, from rest; a PLC on its own clock
/// gets its cycles when the clock of the computer is there.
pub(crate) fn play(from: PlayFrom, steps: Vec<Step>, probes: Vec<Signal>, ctx: &Ctx) -> PlayedLinked {
    let PlayFrom { run, open, setup, args } = from;
    let total: f64 = steps.iter().map(|s| if let Step::Wait(t) = s { *t } else { 0.0 }).sum();
    let mut link = open_link(open.as_ref(), &setup, &args);
    let missing = link.as_ref().map(|l| l.missing()).unwrap_or_default();
    let started = Instant::now();
    let mut recorded: Option<Recorder> = None;
    let outcome = scenario::play_on(
        run,
        &steps,
        &mut |request: &ScanRequest| {
            if ctx.cancelled() {
                return Err(PlcError::new(tr("Cancelled")));
            }
            if total > 0.0 {
                ctx.progress((request.time / total) as f32, "");
            }
            if setup.mode == Mode::Free {
                let due = started + Duration::from_secs_f64(request.time.max(0.0));
                std::thread::sleep(due.saturating_duration_since(Instant::now()));
            }
            match &mut link {
                Ok(link) => link.scan(request),
                Err(e) => Err(e.clone()),
            }
        },
        &mut |run| match recorded.as_mut() {
            Some(rec) => rec.sample(run),
            None => recorded = Some(recording(run, &probes)),
        },
    );
    let link = link.ok().filter(|_| outcome.run.plc().running());
    PlayedLinked { outcome, recorder: recorded.unwrap_or_default(), link, missing }
}
