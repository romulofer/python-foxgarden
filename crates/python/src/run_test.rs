use std::path::PathBuf;

use super::*;

fn spec(entry_point: &str) -> RunSpec {
    RunSpec {
        entry_point: entry_point.to_string(),
        ..RunSpec::default()
    }
}

#[test]
fn the_file_runs_with_flags_before_it_and_arguments_after() {
    let dir = tempfile::tempdir().unwrap();
    let run = RunSpec {
        entry_point: "/p/app.py".to_string(),
        vm_args: "-X dev".to_string(),
        program_args: "--port 80".to_string(),
        env: vec![("MODE".to_string(), "test".to_string())],
        working_dir: None,
        file: None,
    };
    let command = command(dir.path(), &run);
    assert_eq!(command.args, ["-X", "dev", "/p/app.py", "--port", "80"]);
    assert_eq!(command.cwd, dir.path());
    assert!(command.env.contains(&("MODE".to_string(), "test".to_string())));
}

#[test]
fn output_is_unbuffered_so_the_run_panel_sees_it_as_it_happens() {
    let dir = tempfile::tempdir().unwrap();
    let command = command(dir.path(), &spec("app.py"));
    assert!(command.env.contains(&("PYTHONUNBUFFERED".to_string(), "1".to_string())));
}

#[test]
fn a_working_directory_of_the_run_is_honoured() {
    let dir = tempfile::tempdir().unwrap();
    let run = RunSpec {
        working_dir: Some(PathBuf::from("/elsewhere")),
        ..spec("app.py")
    };
    assert_eq!(command(dir.path(), &run).cwd, PathBuf::from("/elsewhere"));
}

#[test]
fn a_test_run_hands_the_node_id_to_pytest_through_the_interpreter() {
    let dir = tempfile::tempdir().unwrap();
    let command = test_command(dir.path(), "/p/test_calc.py::TestCalc::test_adds").to_command();
    let args: Vec<_> = command.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
    let report = format!("--junitxml={}", crate::junit::report_path(dir.path()).display());
    assert_eq!(args, ["-m", "pytest", "/p/test_calc.py::TestCalc::test_adds", report.as_str()]);
    assert_eq!(command.get_current_dir(), Some(dir.path()));
}

#[test]
fn a_test_run_starts_without_the_report_of_the_last_one() {
    let dir = tempfile::tempdir().unwrap();
    let report = junit::report_path(dir.path());
    std::fs::write(&report, "<testsuite/>").unwrap();
    let _ = test_command(dir.path(), "/p/test_calc.py");
    assert!(!report.exists());
}

#[test]
fn several_tests_are_arguments_of_one_run() {
    let dir = tempfile::tempdir().unwrap();
    let command = test_command(dir.path(), "a.py::test_a\nb.py::test_b[1 2]");
    assert_eq!(command.args[..4], ["-m", "pytest", "a.py::test_a", "b.py::test_b[1 2]"]);
}

#[test]
fn a_file_and_a_test_in_one_run_in_any_folder() {
    for entry in ["/p/tool.py", "gui.pyw", "/p/test_a.py::TestA::test_x[a.b]"] {
        assert!(is_script(entry), "{entry}");
    }
    for entry in ["/p/stub.pyi", "/p/App.java", "com.example.App", ""] {
        assert!(!is_script(entry), "{entry}");
    }
}

#[test]
fn a_project_runs_its_main_file_whether_it_has_a_guard_or_not() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(main_file(dir.path()), None);
    std::fs::write(dir.path().join("main.py"), "print('hi')\n").unwrap();
    let main = main_file(dir.path()).unwrap();
    assert_eq!((main.label.as_str(), Path::new(&main.entry_point)), ("main.py", dir.path().join("main.py").as_path()));
}
