use fg_extension::RunSpec;

use super::*;

const DEBUGGER: &str = "-Xfrozen_modules=off -m debugpy --connect 127.0.0.1:5005 --wait-for-client --configure-subProcess False";

fn arguments(target: DebugTarget) -> String {
    let dir = tempfile::tempdir().unwrap();
    command(dir.path(), target, 5005).args.join(" ")
}

#[test]
fn a_file_runs_under_the_debugger_with_the_interpreters_options_before_it() {
    let run = RunSpec {
        entry_point: "/p/app.py".to_string(),
        vm_args: "-X dev".to_string(),
        program_args: "--name x".to_string(),
        ..RunSpec::default()
    };
    assert_eq!(arguments(DebugTarget::Program(&run)), format!("-X dev {DEBUGGER} /p/app.py --name x"));
}

#[test]
fn tests_run_under_the_debugger_as_they_do_without() {
    let one = arguments(DebugTarget::Tests("test_a.py::test_one"));
    assert!(one.starts_with(&format!("{DEBUGGER} -m pytest test_a.py::test_one --junitxml=")), "{one}");
    let all = arguments(DebugTarget::AllTests);
    assert!(all.starts_with(&format!("{DEBUGGER} -m pytest --junitxml=")), "{all}");
}

#[test]
fn the_adapter_waits_for_the_program_where_it_is_told() {
    let attach = DebugAttach { host: "127.0.0.1".to_string(), port: 0, source_roots: Vec::new() };
    let arguments: serde_json::Value = serde_json::from_str(&attach_arguments(&attach)).unwrap();
    assert_eq!(arguments["listen"], json!({ "host": "127.0.0.1", "port": 0 }));
}
