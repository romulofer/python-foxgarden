//! Ruff as a linter, for the projects that use it.

use std::path::{Path, PathBuf};

use fg_extension::{CommandSpec, LintFinding, LintFix, Linter, ProblemSeverity, SaveEdit};
use serde_json::Value;

use crate::formatter::{find_ruff, is_configured_for_ruff};

/// The rules that mean the code will fail when it runs. Ruff calls all it
/// finds an error; its own language server marks only these as such.
const ERRORS: [&str; 1] = ["F821"];

/// What checks `file`: Ruff, given its text on the standard input. `None` in a
/// project that neither configures it nor has it in its environment.
pub(crate) fn linter(project_root: &Path, file: &Path) -> Option<Linter> {
    let on_path: Vec<PathBuf> = std::env::var_os("PATH").map(|path| std::env::split_paths(&path).collect()).unwrap_or_default();
    linter_in(project_root, file, &on_path)
}

fn linter_in(project_root: &Path, file: &Path, on_path: &[PathBuf]) -> Option<Linter> {
    let mut folders = file.ancestors().skip(1).take_while(|folder| folder.starts_with(project_root));
    // One that merely happens to be on the path says nothing of the project.
    let on_path = if folders.any(is_configured_for_ruff) { on_path } else { &[] };
    let command = CommandSpec::new(find_ruff(project_root, on_path)?, project_root)
        .args(["check", "--force-exclude", "--output-format", "json", "--stdin-filename"])
        .args([file.display().to_string(), "-".to_string()]);
    Some(Linter { name: "Ruff".to_string(), command, reads_saved_file: false })
}

/// Reads the report Ruff wrote about `source`. Where there is none, what it says
/// is wrong.
pub(crate) fn findings(source: &str, stdout: &str, stderr: &str) -> Result<Vec<LintFinding>, String> {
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
