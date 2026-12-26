//! Debugging with `debugpy`: the process that runs a file or the tests under it,
//! and its adapter.
//!
//! Installed by the user into the project's environment (`pip install debugpy`),
//! as it has to be imported by the interpreter that runs the program. Its adapter
//! waits for the program, which connects to it as soon as it starts.

use std::path::Path;

use fg_extension::{CommandSpec, DebugAdapterContribution, DebugAdapterStart, DebugAttach, DebugTarget, ExceptionFilter, LocalizedText};
use serde_json::json;

use crate::{PYTHON, environments, exceptions, run};

pub const DEBUGPY: &str = "debugpy";

pub(crate) fn contribution() -> DebugAdapterContribution {
    DebugAdapterContribution {
        language_id: PYTHON.to_string(),
        adapter_id: DEBUGPY.to_string(),
        start: DebugAdapterStart::Process {
            waiting_event: "debugpyWaitingForServer".to_string(),
            child_event: Some("debugpyAttach".to_string()),
            install: "pip install debugpy".to_string(),
        },
        also_debugs: Vec::new(),
        also_reads: Vec::new(),
        exception_filters: vec![
            exception_filter("uncaught", "Não capturadas", "Uncaught", true),
            exception_filter("userUnhandled", "Não capturadas pelo projeto, como as dos testes", "Not caught by the project, as in tests", false),
            exception_filter("raised", "Todas as do projeto", "All of the project's", false),
        ],
        pauses_by_class: true,
        known_exceptions: exceptions::BUILT_IN.iter().map(|name| name.to_string()).collect(),
    }
}

fn exception_filter(id: &str, pt: &str, en: &str, is_default: bool) -> ExceptionFilter {
    let labels = vec![LocalizedText::new("pt-BR", pt), LocalizedText::new("en-US", en)];
    ExceptionFilter { id: id.to_string(), labels, is_default }
}

pub(crate) fn adapter_command(project_root: &Path) -> CommandSpec {
    CommandSpec::new(environments::interpreter(project_root), project_root.to_path_buf()).args(["-m", "debugpy.adapter"])
}

/// What the adapter is to do: wait for the program, stay out of the libraries'
/// code, and list neither functions nor names such as `__doc__` among the
/// variables.
pub(crate) fn attach_arguments(attach: &DebugAttach) -> String {
    json!({
        "listen": { "host": attach.host, "port": attach.port },
        "justMyCode": true,
        "variablePresentation": { "special": "hide", "function": "hide" },
    })
    .to_string()
}

/// The process that runs `target` and connects to the debugger on `port` before
/// the first line of the project's.
pub(crate) fn command(project_root: &Path, target: DebugTarget<'_>, port: u16) -> Option<CommandSpec> {
    let (mut spec, interpreter_options) = match target {
        DebugTarget::Program(run) => (run::command(project_root, run), run.vm_arguments().len()),
        DebugTarget::Tests(filter) => (run::test_command(project_root, filter), 0),
        DebugTarget::AllTests => (run::test_command(project_root, ""), 0),
        DebugTarget::Task(_) => return None,
    };
    let debugger = [
        // Python 3.11 and later keep parts of the standard library where the
        // debugger cannot follow, and debugpy warns of it on each start.
        "-Xfrozen_modules=off",
        "-m",
        "debugpy",
        "--connect",
        &format!("127.0.0.1:{port}"),
        "--wait-for-client",
    ]
    .map(str::to_string);
    spec.args.splice(interpreter_options..interpreter_options, debugger);
    Some(spec)
}

#[cfg(test)]
#[path = "debug_test.rs"]
mod debug_test;
