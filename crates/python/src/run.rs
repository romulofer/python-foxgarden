//! Running a Python file or tests with the interpreter of the project.
//!
//! There is nothing to compile, so a run starts the file at once.

use std::path::Path;

use fg_extension::{CommandSpec, RunKind, RunSpec, RunTarget, interpreter_of_file};

use crate::environments::interpreter;
use crate::junit;

/// The process that runs `run.entry_point`, a path to the file, with the
/// project's interpreter. Output is unbuffered: the run panel reads a pipe,
/// and Python buffers a pipe's output until the program ends.
pub(crate) fn command(project_root: &Path, run: &RunSpec) -> CommandSpec {
    let cwd = run.working_dir.clone().unwrap_or_else(|| project_root.to_path_buf());
    let mut spec = CommandSpec::new(interpreter(project_root), cwd)
        .args(run.vm_arguments())
        .arg(run.entry_point.clone())
        .args(run.program_arguments())
        .env("PYTHONUNBUFFERED", "1");
    for (key, value) in &run.env {
        spec = spec.env(key.clone(), value.clone());
    }
    spec
}

/// Whether `entry_point` is a Python file, or a test in one: any interpreter
/// runs it, in a folder of any kind. A stub (`.pyi`) holds nothing to run.
pub(crate) fn is_script(entry_point: &str) -> bool {
    let file = entry_point.split("::").next().unwrap_or_default();
    match Path::new(file).extension() {
        Some(extension) => extension == "py" || extension == "pyw",
        None => interpreter_of_file(Path::new(file)).is_some_and(|name| name == "python" || name == "pypy"),
    }
}

/// The project's `main.py`, which it runs with or without a main guard.
pub(crate) fn main_file(project_root: &Path) -> Option<RunTarget> {
    let file = project_root.join("main.py");
    file.is_file().then(|| RunTarget {
        line: 0,
        kind: RunKind::Main,
        entry_point: file.display().to_string(),
        label: "main.py".to_string(),
    })
}

/// The process that runs the tests `node_id` names (a pytest node id: a file,
/// or `file::Class::test`; several, one a line) through the project's
/// interpreter, which is what puts the project's own packages on the path.
pub(crate) fn test_command(project_root: &Path, node_id: &str) -> CommandSpec {
    // The command is built to be run at once. A run that writes no report
    // (pytest missing from the interpreter) must not show the last run's.
    let _ = std::fs::remove_file(junit::report_path(project_root));
    CommandSpec::new(interpreter(project_root), project_root.to_path_buf())
        .args(["-m", "pytest"])
        .args(node_id.lines())
        .arg(format!("--junitxml={}", junit::report_path(project_root).display()))
        .env("PYTHONUNBUFFERED", "1")
}

#[cfg(test)]
#[path = "run_test.rs"]
mod run_test;
