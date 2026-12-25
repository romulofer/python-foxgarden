//! What formats a project's files: Ruff or Black, whichever its configuration
//! names, else the one its environment holds.

use std::path::{Path, PathBuf};

use fg_extension::CommandSpec;

use crate::environments::environment_program;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tool {
    Ruff,
    Black,
}

impl Tool {
    fn program(self) -> &'static str {
        match self {
            Self::Ruff => "ruff",
            Self::Black => "black",
        }
    }

    /// Formats what it is given as if it were `file`. One that the project
    /// leaves out comes back as it was.
    fn arguments(self, file: &Path) -> Vec<String> {
        let file = file.display().to_string();
        let arguments: &[&str] = match self {
            Self::Ruff => &["format", "--force-exclude", "--stdin-filename", &file, "-"],
            Self::Black => &["--quiet", "--stdin-filename", &file, "-"],
        };
        arguments.iter().map(|argument| (*argument).to_string()).collect()
    }
}

/// The command that formats `file`, given its text on the standard input.
/// `None` in a project with neither; `Err` where the one it is configured for is
/// not on this machine.
pub(crate) fn formatter(project_root: &Path, file: &Path) -> Option<Result<CommandSpec, String>> {
    let on_path: Vec<PathBuf> = std::env::var_os("PATH").map(|path| std::env::split_paths(&path).collect()).unwrap_or_default();
    formatter_in(project_root, file, &on_path)
}

fn formatter_in(project_root: &Path, file: &Path, on_path: &[PathBuf]) -> Option<Result<CommandSpec, String>> {
    let command = |tool: Tool, program: PathBuf| Ok(CommandSpec::new(program, project_root).args(tool.arguments(file)));
    let Some(tool) = configured(project_root, file) else {
        // One that merely happens to be on the path says nothing of the project.
        let (tool, program) = [Tool::Ruff, Tool::Black]
            .into_iter()
            .find_map(|tool| Some((tool, environment_program(project_root, tool.program())?)))?;
        return Some(command(tool, program));
    };
    Some(match find(tool, project_root, on_path) {
        Some(program) => command(tool, program),
        None => Err(format!("the project is formatted by {}, which is neither in its environment nor on the PATH", tool.program())),
    })
}

/// The project's own Ruff, else the one in a folder of `on_path`.
pub(crate) fn find_ruff(project_root: &Path, on_path: &[PathBuf]) -> Option<PathBuf> {
    find(Tool::Ruff, project_root, on_path)
}

fn find(tool: Tool, project_root: &Path, on_path: &[PathBuf]) -> Option<PathBuf> {
    let name = format!("{}{}", tool.program(), std::env::consts::EXE_SUFFIX);
    environment_program(project_root, tool.program())
        .or_else(|| on_path.iter().map(|folder| folder.join(&name)).find(|program| program.is_file()))
}

/// The tool the configuration nearest to `file` is of. Where both are
/// configured it is Black: Ruff then checks the code and does not format it.
fn configured(project_root: &Path, file: &Path) -> Option<Tool> {
    file.ancestors().skip(1).take_while(|folder| folder.starts_with(project_root)).find_map(|folder| {
        if has_table(folder, "tool.black") && !has_table(folder, "tool.ruff.format") {
            return Some(Tool::Black);
        }
        is_configured_for_ruff(folder).then_some(Tool::Ruff)
    })
}

pub(crate) fn is_configured_for_ruff(folder: &Path) -> bool {
    has_table(folder, "tool.ruff") || ["ruff.toml", ".ruff.toml"].iter().any(|name| folder.join(name).is_file())
}

/// Whether the `pyproject.toml` of `folder` has the `table` or one inside of it.
fn has_table(folder: &Path, table: &str) -> bool {
    let config = std::fs::read_to_string(folder.join("pyproject.toml")).unwrap_or_default();
    config
        .lines()
        .filter_map(|line| line.trim().strip_prefix('['))
        .any(|name| name.strip_prefix(table).is_some_and(|rest| rest.starts_with([']', '.'])))
}

#[cfg(test)]
#[path = "formatter_test.rs"]
mod formatter_test;
