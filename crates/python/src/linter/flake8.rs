//! Flake8.

use std::path::{Path, PathBuf};

use fg_extension::{CommandSpec, LintFinding, Linter, ProblemSeverity};

use super::{Lines, configured_program, first_line, has_section};

pub(super) const NAME: &str = "Flake8";

/// Whether the code will fail when it runs: its syntax, and names that are not
/// there.
const ERRORS: [&str; 5] = ["E9", "F63", "F7", "F82", "E1129"];

pub(super) fn linter(project_root: &Path, file: &Path, on_path: &[PathBuf]) -> Option<Linter> {
    let is_configured = |folder: &Path| folder.join(".flake8").is_file() || ["setup.cfg", "tox.ini"].iter().any(|name| has_section(folder, name, "flake8"));
    let (program, folder) = configured_program(project_root, file, on_path, "flake8", is_configured)?;
    let command = CommandSpec::new(program, folder)
        .args(["--format=%(row)d:%(col)d: %(code)s %(text)s", "--stdin-display-name"])
        .args([file.display().to_string(), "-".to_string()]);
    Some(Linter { name: NAME.to_string(), command, reads_saved_file: false, fix_all: None })
}

pub(super) fn findings(source: &str, stdout: &str, stderr: &str) -> Result<Vec<LintFinding>, String> {
    let lines = Lines::of(source);
    let found: Vec<LintFinding> = stdout.lines().filter_map(|line| finding(line, &lines)).collect();
    if found.is_empty() && !stderr.trim().is_empty() { Err(first_line(stderr)) } else { Ok(found) }
}

/// `6:19: F821 undefined name 'x'`
fn finding(line: &str, lines: &Lines) -> Option<LintFinding> {
    let (place, told) = line.split_once(": ")?;
    let (row, column) = place.split_once(':')?;
    let (code, message) = told.split_once(' ')?;
    let row = row.parse::<usize>().ok()?.checked_sub(1)?;
    let column = column.parse::<usize>().ok()?.saturating_sub(1);
    // Pycodestyle goes by the characters of a line. The others take the column
    // from Python's syntax tree.
    let start = if code.starts_with(['E', 'W']) { lines.byte_of_char(row, column) } else { lines.byte_of_byte(row, column) };
    Some(LintFinding {
        range: start..lines.word_end(start),
        severity: if ERRORS.iter().any(|error| code.starts_with(error)) { ProblemSeverity::Error } else { ProblemSeverity::Warning },
        message: message.to_string(),
        rule: Some(code.to_string()),
        is_syntax: code == "E999",
        fixes: Vec::new(),
    })
}

#[cfg(test)]
#[path = "flake8_test.rs"]
mod flake8_test;
