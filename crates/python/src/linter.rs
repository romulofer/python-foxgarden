//! The linters a Python project may use: Ruff here, Flake8, Pylint and mypy in
//! `linter/`.

use std::path::{Path, PathBuf};

use fg_extension::{CommandSpec, LintFinding, LintFix, Linter, ProblemSeverity, SaveEdit};
use serde_json::Value;

use crate::environments::environment_program;
use crate::formatter::{find_ruff, is_configured_for_ruff};

mod flake8;
mod mypy;
mod pylint;

/// The rules that mean the code will fail when it runs. Ruff calls all it
/// finds an error; its own language server marks only these as such.
const ERRORS: [&str; 1] = ["F821"];

/// What checks `file`: every linter the project configures that is on this
/// machine, or has in its environment.
pub(crate) fn linters(project_root: &Path, file: &Path) -> Vec<Linter> {
    let on_path: Vec<PathBuf> = std::env::var_os("PATH").map(|path| std::env::split_paths(&path).collect()).unwrap_or_default();
    let linters = [ruff_in, flake8::linter, pylint::linter, mypy::linter];
    linters.iter().filter_map(|linter| linter(project_root, file, &on_path)).collect()
}

/// Reads what `linter` wrote about `source`.
pub(crate) fn findings(linter: &Linter, source: &str, stdout: &str, stderr: &str) -> Result<Vec<LintFinding>, String> {
    match linter.name.as_str() {
        flake8::NAME => flake8::findings(source, stdout, stderr),
        pylint::NAME => pylint::findings(source, stdout, stderr),
        mypy::NAME => mypy::findings(linter, source, stdout, stderr),
        _ => ruff_findings(source, stdout, stderr),
    }
}

/// Whether `file` is what one of them reads its configuration from.
pub(crate) fn is_config(file: &Path) -> bool {
    const NAMES: [&str; 11] = [
        "pyproject.toml", "ruff.toml", ".ruff.toml", "setup.cfg", "tox.ini", ".flake8", "pylintrc", ".pylintrc", "mypy.ini", ".mypy.ini",
        "pylintrc.toml",
    ];
    file.file_name().is_some_and(|name| NAMES.iter().any(|config| name == *config))
}

/// The program `name` and the folder to start it in. That is the nearest one up
/// to the project's own that `is_configured`, as each of them takes its
/// configuration from where it is started; a program that merely happens to be
/// on the path says nothing of a project that configures none.
fn configured_program(
    project_root: &Path,
    file: &Path,
    on_path: &[PathBuf],
    name: &str,
    is_configured: impl Fn(&Path) -> bool,
) -> Option<(PathBuf, PathBuf)> {
    let mut folders = file.ancestors().skip(1).take_while(|folder| folder.starts_with(project_root));
    let folder = folders.find(|folder| is_configured(folder));
    let own = environment_program(project_root, name);
    let program = own.or_else(|| {
        let name = format!("{name}{}", std::env::consts::EXE_SUFFIX);
        folder.and_then(|_| on_path.iter().map(|on_path| on_path.join(&name)).find(|program| program.is_file()))
    })?;
    Some((program, folder.unwrap_or(project_root).to_path_buf()))
}

/// Whether `file` in `folder` has a section that begins with `[start`.
fn has_section(folder: &Path, file: &str, start: &str) -> bool {
    std::fs::read_to_string(folder.join(file))
        .is_ok_and(|text| text.lines().filter_map(|line| line.trim().strip_prefix('[')).any(|name| name.starts_with(start)))
}

/// Where lines and columns are in a text's bytes, both counted from 0. One past
/// the text is its end.
struct Lines<'a> {
    source: &'a str,
    /// The byte each line starts at.
    starts: Vec<usize>,
}

impl<'a> Lines<'a> {
    fn of(source: &'a str) -> Self {
        Self { source, starts: std::iter::once(0).chain(source.match_indices('\n').map(|(at, _)| at + 1)).collect() }
    }

    fn line(&self, line: usize) -> Option<(usize, &'a str)> {
        let start = *self.starts.get(line)?;
        let end = self.starts.get(line + 1).copied().unwrap_or(self.source.len());
        Some((start, &self.source[start..end]))
    }

    /// `column` in characters.
    fn byte_of_char(&self, line: usize, column: usize) -> usize {
        self.line(line).map_or(self.source.len(), |(start, text)| start + text.char_indices().nth(column).map_or(text.len(), |(at, _)| at))
    }

    /// `column` in bytes of UTF-8, as Python's own syntax tree has it.
    fn byte_of_byte(&self, line: usize, column: usize) -> usize {
        self.line(line).map_or(self.source.len(), |(start, text)| start + text.floor_char_boundary(column))
    }

    /// The end of the word at `byte`, for a problem told by its start alone.
    fn word_end(&self, byte: usize) -> usize {
        let rest = &self.source[byte..];
        byte + rest.find(|c: char| !c.is_alphanumeric() && c != '_').unwrap_or(rest.len())
    }
}

/// What says why a linter gave no report: the last line of Python's traceback,
/// else the first one there is.
fn first_line(output: &str) -> String {
    let mut lines = output.lines().map(str::trim).filter(|line| !line.is_empty());
    let line = if output.trim_start().starts_with("Traceback") { lines.next_back() } else { lines.next() };
    line.unwrap_or("it gave no report").to_string()
}

fn ruff_in(project_root: &Path, file: &Path, on_path: &[PathBuf]) -> Option<Linter> {
    let mut folders = file.ancestors().skip(1).take_while(|folder| folder.starts_with(project_root));
    // One that merely happens to be on the path says nothing of the project.
    let on_path = if folders.any(is_configured_for_ruff) { on_path } else { &[] };
    let command = CommandSpec::new(find_ruff(project_root, on_path)?, project_root)
        .args(["check", "--force-exclude", "--output-format", "json", "--stdin-filename"])
        .args([file.display().to_string(), "-".to_string()]);
    Some(Linter { name: "Ruff".to_string(), command, reads_saved_file: false, fix_all: None })
}

/// Reads the report Ruff wrote about `source`. Where there is none, what it says
/// is wrong.
fn ruff_findings(source: &str, stdout: &str, stderr: &str) -> Result<Vec<LintFinding>, String> {
    let Ok(Value::Array(report)) = serde_json::from_str(stdout.trim()) else { return Err(first_problem(stderr)) };
    let lines: Vec<&str> = source.split_inclusive('\n').collect();
    let starts: Vec<usize> = lines.iter().scan(0, |start, line| Some(std::mem::replace(start, *start + line.len()))).collect();
    // Counted from 1, the column in characters. One past the text is its end.
    let byte_at = |position: &Value| {
        let number = |name: &str| usize::try_from(position[name].as_u64()?).ok()?.checked_sub(1);
        let (row, column) = (number("row")?, number("column")?);
        let Some((start, line)) = starts.get(row).zip(lines.get(row)) else { return Some(source.len()) };
        Some(start + line.char_indices().nth(column).map_or(line.len(), |(at, _)| at))
    };
    let edit = |edit: &Value| {
        let (start, end) = (byte_at(&edit["location"])?, byte_at(&edit["end_location"])?);
        Some(SaveEdit { start, end, text: edit["content"].as_str()?.to_string() })
    };
    let fix = |fix: &Value| {
        let applicability = fix["applicability"].as_str().unwrap_or("safe");
        let edits = fix["edits"].as_array()?.iter().map(edit).collect::<Option<Vec<SaveEdit>>>()?;
        // "display" is for reading only: Ruff would not do it itself.
        (applicability != "display").then(|| LintFix {
            title: fix["message"].as_str().map(str::to_string),
            edits,
            is_automatic: applicability == "safe",
        })
    };
    let finding = |problem: &Value| {
        let start = byte_at(&problem["location"])?;
        let end = byte_at(&problem["end_location"]).unwrap_or(start);
        // Older versions have no code for it.
        let code = problem["code"].as_str().filter(|code| *code != "invalid-syntax");
        let is_error = code.is_none_or(|code| ERRORS.contains(&code));
        Some(LintFinding {
            range: start..end.max(start),
            severity: if is_error { ProblemSeverity::Error } else { ProblemSeverity::Warning },
            message: problem["message"].as_str()?.to_string(),
            rule: code.map(str::to_string),
            is_syntax: code.is_none(),
            fixes: fix(&problem["fix"]).into_iter().collect(),
        })
    };
    Ok(report.iter().filter_map(finding).collect())
}

/// The first line of what Ruff wrote to its standard error, and what it says was
/// the cause.
fn first_problem(stderr: &str) -> String {
    let mut lines = stderr.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with("warning: "));
    let line = lines.next().map_or("it gave no report", |line| line.trim_start_matches("error: ").trim_start_matches("ruff failed"));
    if !line.is_empty() {
        return line.to_string();
    }
    let causes: Vec<&str> = lines.filter_map(|line| line.strip_prefix("Cause: ")).collect();
    causes.join(": ")
}

#[cfg(test)]
#[path = "linter_test.rs"]
mod linter_test;
