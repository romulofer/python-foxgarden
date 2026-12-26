//! Python support for FoxGarden, as an extension.
//!
//! Contributes the language (`.py`, `.pyi`, `.pyw`) and its tree-sitter grammar
//! with a highlight query, a build tool that runs a file with the project's
//! interpreter, run markers on a file's main guard and on its pytest tests, Jedi as its language
//! server, and debugpy as its debugger.

use std::path::{Path, PathBuf};

use fg_extension::{
    BuildTask, DebugAttach, DebugTarget, DebugVariablePath, ExceptionChoice, FreeMember, ProjectSettingOption, TestCase, TestFailureLocation,
    BuildToolContribution, ResolvedServerStart, ServerStartContext, CURRENT_SCHEMA_VERSION, Capability, CommandSpec, Contributions, Extension, ExtensionManifest, FileIcon,
    CommentTokens, GrammarContribution, GrammarSource, LanguageContribution, LanguageId, LintFinding, Linter, NodeKinds, RunKind, RunSpec, RunTarget, ScaffoldSpec, ScriptInterpreters,
};

mod debug;
mod debug_variables;
mod declared_types;
mod environments;
mod exceptions;
mod formatter;
mod junit;
mod linter;
mod main_guard;
mod run;
mod scaffold;
mod server;
mod server_install;
mod test_entry;

pub const PYTHON: &str = "python";
/// The build tool that runs a Python project: there is nothing to build, so it
/// only launches files.
pub const PYTHON_TOOL: &str = "python";

pub struct PythonExtension;

impl Extension for PythonExtension {
    fn manifest(&self) -> ExtensionManifest {
        ExtensionManifest {
            id: "python".to_string(),
            name: "Python".to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            schema_version: CURRENT_SCHEMA_VERSION,
        }
    }

    /// The interpreter is a program this extension starts.
    fn capabilities(&self) -> Vec<Capability> {
        vec![Capability::ProcessExec, Capability::DownloadFile]
    }

    fn check_server_prerequisites(&self, _server_id: &str) -> Result<(), String> {
        server_install::usable_python().map(|_| ())
    }

    fn server_install_commands(&self, _server_id: &str, folder: &Path) -> Result<Vec<CommandSpec>, String> {
        server_install::commands(folder)
    }

    fn contributions(&self) -> Contributions {
        Contributions {
            build_tools: vec![BuildToolContribution {
                id: PYTHON_TOOL.to_string(),
                display_name: "Python".to_string(),
                marker_files: ["pyproject.toml", "requirements.txt", "setup.py", "setup.cfg", "Pipfile", "main.py"]
                    .map(str::to_string)
                    .to_vec(),
            }],
            languages: vec![LanguageContribution {
                id: LanguageId::from(PYTHON),
                display_name: "Python".to_string(),
                file_extensions: vec!["py".to_string(), "pyi".to_string(), "pyw".to_string()],
                filename_patterns: Vec::new(),
                comments: CommentTokens::line("#"),
            }],
            grammars: vec![GrammarContribution {
                language_id: PYTHON.to_string(),
                source: GrammarSource::Builtin(tree_sitter_python::LANGUAGE),
                highlight_query: Some(include_str!("../queries/highlights_python.scm").to_string()),
                node_kinds: node_kinds(),
            }],
            language_servers: vec![server::contribution()],
            debug_adapters: vec![debug::contribution()],
            script_interpreters: vec![ScriptInterpreters::new(PYTHON, &["python", "pypy"])],
            scaffolds: scaffold::contributions(),
            // The Nerd Fonts devicons Python glyph.
            file_icons: vec![FileIcon { language_id: PYTHON.to_string(), glyph: '\u{e73c}' }],
            project_settings: vec![environments::setting()],
            ..Contributions::default()
        }
    }

    fn run_targets(&self, language_id: &str, tree: &tree_sitter::Tree, source: &str, file: &Path) -> Vec<RunTarget> {
        if language_id != PYTHON {
            return Vec::new();
        }
        let mut targets = main_guard::main_guard(tree, source, file);
        targets.extend(test_entry::test_targets(tree, source, file));
        targets.sort_by_key(|target| target.line);
        targets
    }

    /// pytest runs every test of a file named by its path alone.
    fn file_test_filter(&self, file: &Path, targets: &[RunTarget]) -> Option<String> {
        targets.iter().any(|target| target.kind != RunKind::Main).then(|| file.display().to_string())
    }

    /// pytest without a name runs all it collects. Nothing is compiled.
    fn build_command(&self, tool_id: &str, project_root: &Path, task: BuildTask) -> Option<CommandSpec> {
        (tool_id == PYTHON_TOOL && task == BuildTask::Test).then(|| run::test_command(project_root, ""))
    }

    /// They are the interpreter's, as they are for a file.
    fn with_test_runtime_arguments(&self, tool_id: &str, mut command: CommandSpec, arguments: &[String]) -> Option<Result<CommandSpec, String>> {
        (tool_id == PYTHON_TOOL).then(|| {
            command.args.splice(0..0, arguments.iter().cloned());
            Ok(command)
        })
    }

    fn debug_command(&self, tool_id: &str, project_root: &Path, target: DebugTarget<'_>, port: u16) -> Option<Result<CommandSpec, String>> {
        (tool_id == PYTHON_TOOL).then(|| debug::command(project_root, target, port)).flatten().map(Ok)
    }

    fn debug_adapter_command(&self, adapter_id: &str, project_root: &Path, _launcher: Option<&Path>) -> Option<Result<CommandSpec, String>> {
        (adapter_id == debug::DEBUGPY).then(|| Ok(debug::adapter_command(project_root)))
    }

    fn debug_attach_arguments(&self, adapter_id: &str, attach: &DebugAttach) -> Option<String> {
        (adapter_id == debug::DEBUGPY).then(|| debug::attach_arguments(attach))
    }

    fn debug_exception_arguments(&self, adapter_id: &str, chosen: &ExceptionChoice) -> Option<String> {
        (adapter_id == debug::DEBUGPY && !chosen.classes.is_empty()).then(|| exceptions::arguments(chosen))
    }

    fn blocks_are_indented(&self, language_id: &str) -> bool {
        language_id == PYTHON
    }

    fn declared_types(&self, language_id: &str, path: &Path, source: &str) -> Vec<FreeMember> {
        if language_id == PYTHON { declared_types::declared_types(path, source) } else { Vec::new() }
    }

    fn library_folders(&self, language_id: &str, project_root: &Path) -> Vec<PathBuf> {
        if language_id == PYTHON { environments::library_folders(project_root) } else { Vec::new() }
    }

    fn scaffold_files(&self, spec: &ScaffoldSpec) -> Option<Vec<(PathBuf, String)>> {
        scaffold::scaffold_files(spec)
    }

    fn debug_variable_path(&self, language_id: &str, tree: &tree_sitter::Tree, source: &str, byte: usize, paused_byte: usize) -> Option<DebugVariablePath> {
        (language_id == PYTHON).then(|| debug_variables::variable_path(tree, source, byte, paused_byte)).flatten()
    }

    fn test_command(&self, tool_id: &str, project_root: &Path, filter: &str) -> Option<CommandSpec> {
        (tool_id == PYTHON_TOOL).then(|| run::test_command(project_root, filter))
    }

    fn test_results(&self, tool_id: &str, project_root: &Path) -> Vec<TestCase> {
        if tool_id == PYTHON_TOOL { junit::results(project_root) } else { Vec::new() }
    }

    fn failed_tests_filter(&self, tool_id: &str, project_root: &Path, failed: &[&TestCase], _ran: Option<&str>) -> Option<String> {
        (tool_id == PYTHON_TOOL).then(|| junit::failed_filter(project_root, failed)).flatten()
    }

    fn test_failure_location(&self, tool_id: &str, project_root: &Path, case: &TestCase) -> Option<TestFailureLocation> {
        (tool_id == PYTHON_TOOL).then(|| junit::failure_location(project_root, case)).flatten()
    }

    fn resolve_server_start(&self, server_id: &str, context: &ServerStartContext) -> Option<Result<ResolvedServerStart, String>> {
        (server_id == server::JEDI).then(|| Ok(server::resolve(context)))
    }

    fn project_setting_options(&self, setting_id: &str, project_root: &Path) -> Vec<ProjectSettingOption> {
        if setting_id == environments::ENVIRONMENT_SETTING { environments::found(project_root) } else { Vec::new() }
    }

    fn formatter(&self, language_id: &str, project_root: &Path, file: &Path) -> Option<Result<CommandSpec, String>> {
        (language_id == PYTHON).then(|| formatter::formatter(project_root, file)).flatten()
    }

    fn linters(&self, language_id: &str, project_root: &Path, file: &Path) -> Vec<Linter> {
        if language_id == PYTHON { linter::linters(project_root, file) } else { Vec::new() }
    }

    fn lint_findings(&self, linter: &Linter, source: &str, stdout: &str, stderr: &str) -> Result<Vec<LintFinding>, String> {
        linter::findings(linter, source, stdout, stderr)
    }

    fn is_linter_config(&self, file: &Path) -> bool {
        linter::is_config(file)
    }

    fn run_tool(&self, _project_root: &Path, entry_point: &str) -> Option<String> {
        run::is_script(entry_point).then(|| PYTHON_TOOL.to_string())
    }

    fn project_entry_points(&self, project_root: &Path) -> Vec<RunTarget> {
        run::main_file(project_root).into_iter().collect()
    }

    fn run_command(&self, tool_id: &str, project_root: &Path, run: &RunSpec) -> Option<Result<CommandSpec, String>> {
        (tool_id == PYTHON_TOOL).then(|| Ok(run::command(project_root, run)))
    }
}

/// Checked against `tree-sitter-python` 0.25.0's real parse output: a `def` or
/// `class` body is a `block`, and a decorated one is wrapped in a
/// `decorated_definition` whose header line is the decorator, so only the
/// definitions themselves are pinned.
fn node_kinds() -> NodeKinds {
    NodeKinds {
        scopes: vec!["class_definition".to_string(), "function_definition".to_string()],
        foldable: vec!["block".to_string()],
        import: Some("import_statement".to_string()),
    }
}

#[cfg(test)]
#[path = "lib_test.rs"]
mod lib_test;
