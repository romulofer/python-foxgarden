//! mypy, which checks a file together with what it imports, and so reads it from
//! the disk.

use std::path::{Path, PathBuf};

use fg_extension::{CommandSpec, LintFinding, Linter, ProblemSeverity};

use super::{Lines, configured_program, first_line, has_section};

pub(super) const NAME: &str = "mypy";

pub(super) fn linter(project_root: &Path, file: &Path, on_path: &[PathBuf]) -> Option<Linter> {
    let is_configured = |folder: &Path| {
        ["mypy.ini", ".mypy.ini"].iter().any(|name| folder.join(name).is_file())
            || has_section(folder, "pyproject.toml", "tool.mypy")
            || has_section(folder, "setup.cfg", "mypy")
    };
    let (program, folder) = configured_program(project_root, file, on_path, "mypy", is_configured)?;
    let options = [
        "--no-pretty",
        "--show-column-numbers",
        "--show-error-end",
        "--show-absolute-path",
        "--hide-error-context",
        "--no-error-summary",
        "--no-color-output",
    ];
    let command = CommandSpec::new(program, folder).args(options).arg(file.display().to_string());
    Some(Linter { name: NAME.to_string(), command, reads_saved_file: true, fix_all: None })
}

/// Those of the file itself: it tells of the ones it imports too.
pub(super) fn findings(linter: &Linter, source: &str, stdout: &str, stderr: &str) -> Result<Vec<LintFinding>, String> {
    let file = linter.command.args.last().cloned().unwrap_or_default();
    let lines = Lines::of(source);
    let is_report = |line: &str| line.contains(": error: ") || line.contains(": note: ");
    if !stdout.lines().any(is_report) && !(stdout.trim().is_empty() && stderr.trim().is_empty()) {
        return Err(first_line(if stderr.trim().is_empty() { stdout } else { stderr }));
    }
    Ok(stdout.lines().filter_map(|line| finding(line, &file, &lines)).collect())
}

/// `/p/a.py:7:12:7:20: error: Name "x" is not defined  [name-defined]`, all of
/// it counted from 1 and the last column included.
fn finding(line: &str, file: &str, lines: &Lines) -> Option<LintFinding> {
    let (place, told) = line.strip_prefix(file)?.strip_prefix(':')?.split_once(": error: ")?;
    let numbers: Vec<usize> = place.split(':').map(|number| number.parse().ok()).collect::<Option<_>>()?;
    let (row, column) = (numbers.first()?.checked_sub(1)?, numbers.get(1).map_or(0, |column| column.saturating_sub(1)));
    let start = lines.byte_of_char(row, column);
    let end = numbers.get(2).zip(numbers.get(3)).map_or(start, |(row, column)| lines.byte_of_char(row.saturating_sub(1), *column));
    let (message, rule) = match told.rsplit_once("  [") {
        Some((message, rule)) => (message, rule.strip_suffix(']')),
        None => (told, None),
    };
    Some(LintFinding {
        range: start..end.max(start),
        severity: ProblemSeverity::Error,
        message: message.to_string(),
        rule: rule.map(str::to_string),
        is_syntax: rule == Some("syntax"),
        fixes: Vec::new(),
    })
}

#[cfg(test)]
#[path = "mypy_test.rs"]
mod mypy_test;
