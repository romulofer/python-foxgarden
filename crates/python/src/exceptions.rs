//! The classes of exceptions debugpy pauses on.

use fg_extension::ExceptionChoice;
use serde_json::{Value, json};

/// Those of the language, and the standard library's that programs meet most.
pub(crate) const BUILT_IN: &[&str] = &[
    "ArithmeticError",
    "AssertionError",
    "AttributeError",
    "BaseException",
    "BaseExceptionGroup",
    "BlockingIOError",
    "BrokenPipeError",
    "BufferError",
    "ChildProcessError",
    "ConnectionAbortedError",
    "ConnectionError",
    "ConnectionRefusedError",
    "ConnectionResetError",
    "DeprecationWarning",
    "EOFError",
    "Exception",
    "ExceptionGroup",
    "FileExistsError",
    "FileNotFoundError",
    "FloatingPointError",
    "GeneratorExit",
    "ImportError",
    "IndentationError",
    "IndexError",
    "InterruptedError",
    "IsADirectoryError",
    "KeyError",
    "KeyboardInterrupt",
    "LookupError",
    "MemoryError",
    "ModuleNotFoundError",
    "NameError",
    "NotADirectoryError",
    "NotImplementedError",
    "OSError",
    "OverflowError",
    "PermissionError",
    "ProcessLookupError",
    "RecursionError",
    "ReferenceError",
    "RuntimeError",
    "RuntimeWarning",
    "StopAsyncIteration",
    "StopIteration",
    "SyntaxError",
    "SystemError",
    "SystemExit",
    "TimeoutError",
    "TypeError",
    "UnboundLocalError",
    "UnicodeDecodeError",
    "UnicodeEncodeError",
    "UnicodeError",
    "UserWarning",
    "ValueError",
    "Warning",
    "ZeroDivisionError",
    "asyncio.CancelledError",
    "json.JSONDecodeError",
    "sqlite3.IntegrityError",
    "sqlite3.OperationalError",
    "subprocess.CalledProcessError",
    "subprocess.TimeoutExpired",
    "urllib.error.HTTPError",
    "urllib.error.URLError",
];

/// The expression that stands for the chosen classes, without its comments.
fn class_of(chosen: &[String]) -> String {
    let names = chosen.iter().map(|name| if name.contains('.') { name.clone() } else { format!("builtins.{name}") });
    let expression = include_str!("exceptions.py").lines().filter(|line| !line.trim_start().starts_with('#'));
    // JSON's strings are Python's too.
    expression.collect::<Vec<_>>().join("\n").replace("CHOSEN", &json!(names.collect::<Vec<_>>()).to_string())
}

/// What `setExceptionBreakpoints` is sent for exceptions `chosen` by class.
pub(crate) fn arguments(chosen: &ExceptionChoice) -> String {
    let class = class_of(&chosen.classes);
    // The name debugpy wants before that of any class.
    let path = json!([{ "names": ["Python Exceptions"] }, { "names": [class] }]);
    let options = chosen.filters.iter().filter_map(|filter| {
        let mode = match filter.as_str() {
            "raised" => "always",
            "uncaught" => "unhandled",
            "userUnhandled" => "userUnhandled",
            _ => return None,
        };
        Some(json!({ "path": path, "breakMode": mode }))
    });
    json!({ "filters": [], "exceptionOptions": options.collect::<Vec<Value>>() }).to_string()
}

#[cfg(test)]
#[path = "exceptions_test.rs"]
mod exceptions_test;
