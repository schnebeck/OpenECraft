use super::*;
use crate::builtin::testing::*;
use crate::external::External;
use crate::{Info, Origin};
use openecraft_core::sample;
use openecraft_core::simulation::plc::{PlcProgram, StProgram};

/// The mock gateway: this test, started again by a test below as the program of a gateway
/// ([`ENV`] set). `behave` of its settings chooses what it does.
#[test]
fn mock_gateway() {
    if std::env::var_os(ENV).is_none() {
        return;
    }
    serve();
    std::process::exit(0);
}

fn serve() {
    let mut out = std::io::stdout().lock();
    // The test harness has written the name of the test without a line end.
    let _ = writeln!(out);
    let mut say = |v: Json| {
        let _ = writeln!(out, "{v}").and_then(|_| out.flush());
    };
    let mut program: Option<StProgram> = None;
    let mut points: Vec<Point> = Vec::new();
    let mut behave = String::new();
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let m: Json = serde_json::from_str(&line).unwrap();
        if let Some(hello) = m.get("hello") {
            behave = hello["args"]["behave"].as_str().unwrap_or_default().to_string();
            points = hello["points"].as_array().unwrap().iter().map(point).collect();
            program = StProgram::compile(&points, hello["program"].as_str().unwrap()).unwrap();
            match behave.as_str() {
                "hang" => loop {
                    std::thread::sleep(Duration::from_secs(1));
                },
                "free" => say(json!({ "ready": { "modes": ["free"] } })),
                _ => {
                    // A library may print a banner first.
                    let _ = writeln!(std::io::stdout(), "ADS library 3.4");
                    say(json!({ "ready": { "modes": ["lockstep", "free"], "missing": ["GVL_IO.Spare"] } }));
                }
            }
        } else if let Some(scan) = m.get("scan") {
            match behave.as_str() {
                "error" => say(json!({ "error": "ADS error 1861: timeout" })),
                "exit" => {
                    eprintln!("lost the connection to the PLC");
                    std::process::exit(3);
                }
                "slow" => std::thread::sleep(Duration::from_secs(5)),
                _ => say(json!({ "outputs": outputs(program.as_mut().unwrap(), &points, scan) })),
            }
        } else if m.get("stop").is_some() {
            return;
        }
    }
}

fn point(v: &Json) -> Point {
    let ty = match v["type"].as_str().unwrap() {
        "BOOL" => Type::Bool,
        "INT" => Type::Int,
        "TIME" => Type::Time,
        _ => Type::Real,
    };
    Point { name: v["name"].as_str().unwrap().into(), address: v["address"].as_str().unwrap().into(), card: String::new(), input: v["input"].as_bool().unwrap(), ty, symbol: 0, pin: 0, node: 0, branch: 0, rated: 24.0 }
}

/// One cycle of the program of the project, as a PLC that runs it would.
fn outputs(p: &mut StProgram, points: &[Point], scan: &Json) -> Map<String, Json> {
    let inputs: Vec<Value> = points.iter().map(|pt| scan["inputs"].get(&pt.name).and_then(|v| Gateway::value(pt.ty, v)).unwrap_or(Value::zero(pt.ty))).collect();
    let values = p.scan(&inputs, scan["time"].as_f64().unwrap()).unwrap();
    points.iter().zip(values).filter(|(pt, _)| !pt.input).map(|(pt, v)| (pt.name.clone(), Gateway::json(v))).collect()
}

/// The command line of this test binary that runs [`mock_gateway`].
fn mock_run() -> Vec<String> {
    let exe = std::env::current_exe().unwrap().display().to_string();
    vec![exe, "external::gateway::tests::mock_gateway".into(), "--exact".into(), "--nocapture".into(), "--test-threads=1".into()]
}

fn two_points() -> PlcSetup {
    let p = |name: &str, input: bool| Point { name: name.into(), address: String::new(), card: String::new(), input, ty: Type::Bool, symbol: 0, pin: 0, node: 0, branch: 0, rated: 24.0 };
    PlcSetup { points: vec![p("Start", true), p("Valve", false)], program: "Valve := Start;".into(), cycle: 0.01, mode: Mode::Lockstep }
}

fn open(behave: &str, timeouts: Timeouts) -> Result<Gateway, PlcError> {
    let args = json!({ "behave": behave });
    Gateway::open(Path::new("."), &mock_run(), "mock", &two_points(), args.as_object().unwrap(), timeouts)
}

fn scan(g: &mut Gateway, start: bool) -> Result<Vec<Value>, PlcError> {
    g.scan(&ScanRequest { time: 0.01, inputs: vec![Value::Bool(start), Value::Bool(false)] })
}

const SHORT: Timeouts = Timeouts { hello: Duration::from_secs(30), scan: Duration::from_millis(500) };

#[test]
fn a_gateway_says_hello_and_answers_each_cycle() {
    let mut g = open("", SHORT).unwrap();
    assert_eq!(g.modes(), [Mode::Lockstep, Mode::Free]);
    assert_eq!(g.missing(), ["GVL_IO.Spare"]);
    assert_eq!(scan(&mut g, true).unwrap(), [Value::Bool(false), Value::Bool(true)]);
    assert_eq!(scan(&mut g, false).unwrap(), [Value::Bool(false), Value::Bool(false)]);
}

#[test]
fn a_gateway_that_hangs_exits_or_errs_stops_the_run_with_its_message() {
    let started = Instant::now();
    let e = open("hang", Timeouts { hello: Duration::from_secs(2), ..SHORT }).err().unwrap();
    assert!(e.message.contains("did not answer within 2.0 s"), "{}", e.message);
    assert!(started.elapsed() < Duration::from_secs(10), "the hanging program is stopped: {:?}", started.elapsed());
    let mut g = open("slow", SHORT).unwrap();
    assert!(scan(&mut g, true).unwrap_err().message.contains("did not answer within 0.5 s"));
    let mut g = open("exit", SHORT).unwrap();
    let e = scan(&mut g, true).unwrap_err();
    assert!(e.message.contains("The PLC gateway ended") && e.message.contains("lost the connection to the PLC"), "{}", e.message);
    let mut g = open("error", SHORT).unwrap();
    assert_eq!(scan(&mut g, true).unwrap_err().message, "ADS error 1861: timeout");
    let missing = Gateway::open(Path::new("."), &["no_such_gateway_program".into()], "mock", &two_points(), &Map::new(), SHORT).err().unwrap();
    assert!(missing.message.contains("Cannot start no_such_gateway_program"), "{}", missing.message);
}

/// A plugin that declares the mock gateway.
fn with_gateway(s: &mut Session) {
    let run = mock_run();
    let transport: crate::external::Transport = Arc::new(move |request: &Json| {
        assert_eq!(request["method"], "describe");
        Ok(json!({ "plc_gateways": [{ "name": "mock_gateway", "title": "Mock", "run": run, "params": [{ "name": "behave", "kind": "str", "help": "", "required": false }] }] }))
    });
    let info = Info { id: "mock".into(), name: Text::Owned("Mock".into()), version: "1".into(), description: Text::Owned(String::new()) };
    s.plugins.add(&External::new(info, transport), Origin::External("mock".into())).unwrap();
    s.plugins.allow_plc_links(&["mock_gateway"]);
}

#[test]
fn the_conveyor_plays_its_scenarios_against_a_gateway_like_with_its_program_inside() {
    let mut s = with_project(sample::demo_project());
    with_gateway(&mut s);
    let backends = run(&mut s, "list_plc_backends", json!({})).unwrap();
    assert_eq!(backends["plc_backends"][1]["name"], "mock_gateway");
    let v = run(&mut s, "simulate", json!({ "plc": "mock_gateway", "all_scenarios": true })).unwrap();
    assert_eq!(v["passed"], true, "{v}");
    assert_eq!(v["scenarios"][2]["name"], "Part ejected");
    assert_eq!(v["scenarios"][2]["plc"]["missing"], json!(["GVL_IO.Spare"]));
    let v = run(&mut s, "simulate", json!({ "plc": "mock_gateway", "plc_args": { "behave": "error" }, "scenario": "Part ejected" })).unwrap();
    assert_eq!((&v["passed"], &v["plc"]["error"]["message"]), (&json!(false), &json!("ADS error 1861: timeout")));
}

#[test]
fn a_gateway_that_runs_only_on_its_own_clock_is_refused_in_step() {
    let mut s = with_project(sample::demo_project());
    with_gateway(&mut s);
    let e = run(&mut s, "simulate", json!({ "plc": "mock_gateway", "plc_args": { "behave": "free" }, "scenario": "Part ejected" })).unwrap_err();
    assert!(e.contains("cannot run in lockstep"), "{e}");
    let v = run(&mut s, "simulate", json!({ "plc": "mock_gateway", "plc_args": { "behave": "free" }, "plc_mode": "free", "steps": "press -S3; wait 0.1" })).unwrap();
    assert_eq!(v["passed"], true, "{v}");
}
