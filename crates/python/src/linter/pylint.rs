//! Pylint.

use std::path::{Path, PathBuf};

use fg_extension::{CommandSpec, LintFinding, Linter, ProblemSeverity};
use serde_json::Value;

use super::{Lines, configured_program, first_line, has_section};

pub(super) const NAME: &str = "Pylint";

const CONFIG_FILES: [&str; 4] = ["pylintrc", ".pylintrc", "pylintrc.toml", ".pylintrc.toml"];

pub(super) fn linter(project_root: &Path, file: &Path, on_path: &[PathBuf]) -> Option<Linter> {
    let is_configured = |folder: &Path| {
        CONFIG_FILES.iter().any(|name| folder.join(name).is_file())
            || has_section(folder, "pyproject.toml", "tool.pylint")
            || ["setup.cfg", "tox.ini"].iter().any(|name| has_section(folder, name, "pylint"))
    };
    let (program, folder) = configured_program(project_root, file, on_path, "pylint", is_configured)?;
    let command = CommandSpec::new(program, folder).args(["--output-format=json", "--from-stdin"]).arg(file.display().to_string());
    Some(Linter { name: NAME.to_string(), command, reads_saved_file: false, fix_all: None })
}

pub(super) fn findings(source: &str, stdout: &str, stderr: &str) -> Result<Vec<LintFinding>, String> {
    // It writes nothing at all about a file its configuration leaves out.
    if stdout.trim().is_empty() && stderr.trim().is_empty() {
        return Ok(Vec::new());
    }
    let Ok(Value::Array(report)) = serde_json::from_str(stdout.trim()) else { return Err(first_line(stderr)) };
    let lines = Lines::of(source);
    Ok(report.iter().filter_map(|problem| finding(problem, &lines)).collect())
}

fn finding(problem: &Value, lines: &Lines) -> Option<LintFinding> {
    let number = |name: &str| usize::try_from(problem[name].as_u64()?).ok();
    let row = number("line")?.saturating_sub(1);
    let start = lines.byte_of_byte(row, number("column")?);
    let end = number("endLine").zip(number("endColumn")).map(|(line, column)| lines.byte_of_byte(line.saturating_sub(1), column));
    let rule = problem["symbol"].as_str();
    Some(LintFinding {
        range: start..end.unwrap_or_else(|| lines.word_end(start)).max(start),
        severity: if matches!(problem["type"].as_str(), Some("error" | "fatal")) { ProblemSeverity::Error } else { ProblemSeverity::Warning },
        message: problem["message"].as_str()?.to_string(),
        rule: rule.map(str::to_string),
        is_syntax: rule == Some("syntax-error"),
        fixes: Vec::new(),
    })
}

#[cfg(test)]
#[path = "pylint_test.rs"]
mod pylint_test;
