//! The interpreter a project runs on: the one chosen in Settings > Project
//! Settings, else the one of the virtual environment in the project's folder,
//! else the one on the path. And those there are to choose from.

use std::collections::HashSet;
use std::env::consts::EXE_SUFFIX;
use std::path::{Path, PathBuf};

use fg_extension::{
    LocalizedText, PROJECT_CONFIG_FILE, PROJECT_SETTINGS_KEY, ProjectSettingContribution, ProjectSettingKind,
    ProjectSettingOption,
};

use crate::PYTHON_TOOL;

pub(crate) const ENVIRONMENT_SETTING: &str = "python.environment";

/// Folders a project keeps its virtual environment in, in the order they are
/// looked for.
const ENVIRONMENT_DIRS: [&str; 3] = [".venv", "venv", "env"];

/// Where the interpreter is in an environment's folder: Conda's, on Windows,
/// are not in `Scripts`.
const INTERPRETERS: &[&str] = if cfg!(windows) { &["Scripts/python.exe", "python.exe"] } else { &["bin/python", "bin/python3"] };

pub(crate) fn setting() -> ProjectSettingContribution {
    let text = |en: &str, pt: &str| vec![LocalizedText::new("en-US", en), LocalizedText::new("pt-BR", pt)];
    ProjectSettingContribution {
        id: ENVIRONMENT_SETTING.to_string(),
        build_tool_ids: vec![PYTHON_TOOL.to_string()],
        label: text("Python environment", "Ambiente Python"),
        hint: text(
            "An environment's folder, or an interpreter: runs, tests and debugs the project, and tells the language server its packages. Set by the project: the one in .venv, venv or env, else the one on the PATH.",
            "A pasta de um ambiente, ou um interpretador: executa, testa e depura o projeto, e diz ao language server quais são os pacotes. Definido pelo projeto: o de .venv, venv ou env; senão, o do PATH.",
        ),
        kind: ProjectSettingKind::Path,
    }
}

/// The interpreter for the project at `project_root`: the chosen one or its
/// virtual environment's, else whatever `python3` (`python` on Windows) the path
/// finds.
pub(crate) fn interpreter(project_root: &Path) -> PathBuf {
    environment_python(project_root).unwrap_or_else(|| PathBuf::from(if cfg!(windows) { "python" } else { "python3" }))
}

/// The interpreter chosen for the project, else the one of the virtual
/// environment inside it, if it has one.
pub(crate) fn environment_python(project_root: &Path) -> Option<PathBuf> {
    chosen(project_root).or_else(|| ENVIRONMENT_DIRS.iter().find_map(|dir| python_in(&project_root.join(dir))))
}

/// The program `name` installed into the project's environment, if it has one
/// and the program is in it.
pub(crate) fn environment_program(project_root: &Path, name: &str) -> Option<PathBuf> {
    let python = environment_python(project_root)?;
    let beside = python.parent()?;
    let name = format!("{name}{EXE_SUFFIX}");
    // Conda's interpreter, on Windows, is not where the programs are.
    [beside.join(&name), beside.join("Scripts").join(&name)].into_iter().find(|program| program.is_file())
}

/// The interpreter the project's settings name. One that is not on this machine
/// (the file travels with the project) is as good as none; a folder that is, but
/// holds no interpreter, is not passed over: the run then says what is missing.
/// Where the project's interpreter looks for what is imported, without what is
/// inside the project, which is read as its own: Python's library and the
/// packages installed.
pub(crate) fn library_folders(project_root: &Path) -> Vec<PathBuf> {
    // `sys` is a part of the interpreter: a file of the project is not taken for it.
    let mut command = std::process::Command::new(interpreter(project_root));
    let output = command.args(["-c", "import sys; print('\\n'.join(sys.path))"]).current_dir(project_root).env("PYTHONIOENCODING", "utf-8").output();
    let Ok(output) = output else { return Vec::new() };
    let listed = String::from_utf8_lossy(&output.stdout);
    let folders = listed.lines().filter(|line| !line.is_empty()).map(PathBuf::from);
    folders.filter(|folder| folder.is_absolute() && folder.is_dir() && !folder.starts_with(project_root)).collect()
}

fn chosen(project_root: &Path) -> Option<PathBuf> {
    let text = std::fs::read_to_string(project_root.join(PROJECT_CONFIG_FILE)).ok()?;
    let config: serde_json::Value = serde_json::from_str(&text).ok()?;
    let value = config[PROJECT_SETTINGS_KEY][ENVIRONMENT_SETTING].as_str()?.trim();
    if value.is_empty() {
        return None;
    }
    let path = project_root.join(value);
    if path.is_dir() {
        return Some(python_in(&path).unwrap_or_else(|| path.join(INTERPRETERS[0])));
    }
    path.is_file().then_some(path)
}

/// The interpreter of the environment or install in the folder `home`.
fn python_in(home: &Path) -> Option<PathBuf> {
    INTERPRETERS.iter().map(|python| home.join(python)).find(|python| python.is_file())
}

/// The environments and interpreters the project may run on: those in its own
/// folder, then those the tools keep elsewhere (the ones made for this project
/// first), then those on the path.
pub(crate) fn found(project_root: &Path) -> Vec<ProjectSettingOption> {
    let on_path: Vec<PathBuf> = std::env::var_os("PATH").map(|path| std::env::split_paths(&path).collect()).unwrap_or_default();
    found_in(project_root, &shared_folders(), &on_path)
}

/// Where Poetry, Pipenv, virtualenvwrapper, Conda, pyenv and uv keep environments
/// and interpreters.
fn shared_folders() -> Vec<PathBuf> {
    let variable = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty()).map(PathBuf::from);
    let mut folders: Vec<PathBuf> = [variable("WORKON_HOME"), variable("PYENV_ROOT").map(|root| root.join("versions"))]
        .into_iter()
        .flatten()
        .collect();
    if let Some(local) = variable("LOCALAPPDATA") {
        folders.push(local.join("pypoetry/Cache/virtualenvs"));
    }
    if let Some(roaming) = variable("APPDATA") {
        folders.push(roaming.join("uv/python"));
    }
    if let Some(home) = std::env::home_dir() {
        folders.extend(
            [
                ".cache/pypoetry/virtualenvs",
                "Library/Caches/pypoetry/virtualenvs",
                ".local/share/virtualenvs",
                ".virtualenvs",
                "miniconda3/envs",
                "miniforge3/envs",
                "anaconda3/envs",
                ".conda/envs",
                ".pyenv/versions",
                ".local/share/uv/python",
            ]
            .map(|folder| home.join(folder)),
        );
    }
    folders
}

fn found_in(project_root: &Path, shared: &[PathBuf], on_path: &[PathBuf]) -> Vec<ProjectSettingOption> {
    let mut seen = HashSet::new();
    let mut is_new = |path: &Path| std::fs::canonicalize(path).is_ok_and(|path| seen.insert(path));
    let mut options = Vec::new();

    for home in entries(project_root) {
        let is_environment = home.join("pyvenv.cfg").is_file() || home.join("conda-meta").is_dir();
        if is_environment && python_in(&home).is_some() && is_new(&home) {
            // Relative, so that it holds wherever the project is checked out.
            let name = home.file_name().unwrap_or_default().to_string_lossy().into_owned();
            options.push(option(name, version_of(&home)));
        }
    }

    let mut kept: Vec<(bool, PathBuf)> = shared
        .iter()
        .flat_map(|folder| entries(folder))
        .filter(|home| python_in(home).is_some() && is_new(home))
        .map(|home| (!was_made_for(&home, project_root), home))
        .collect();
    // Stable: the rest stay in the order their tools are listed in.
    kept.sort_by_key(|(is_of_another, _)| *is_of_another);
    options.extend(kept.into_iter().map(|(_, home)| option(home.display().to_string(), version_of(&home))));

    for program in on_path.iter().filter(|folder| !folder.ends_with("shims")).flat_map(|folder| entries(folder)) {
        if is_interpreter_name(&program) && program.is_file() && is_new(&program) {
            let version = std::fs::canonicalize(&program).ok().as_deref().and_then(version_in_name);
            options.push(option(program.display().to_string(), version));
        }
    }
    options
}

fn option(value: String, version: Option<String>) -> ProjectSettingOption {
    let label = version.map_or_else(|| "Python".to_string(), |version| format!("Python {version}"));
    ProjectSettingOption { value, label: vec![LocalizedText::new("en-US", &label)] }
}

/// What is in `folder`, by name; nothing where it cannot be read.
fn entries(folder: &Path) -> Vec<PathBuf> {
    let mut entries: Vec<PathBuf> =
        std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path()).collect();
    entries.sort();
    entries
}

/// Whether the environment in `home` is this project's: Pipenv and
/// virtualenvwrapper write the project's folder in it.
fn was_made_for(home: &Path, project_root: &Path) -> bool {
    std::fs::read_to_string(home.join(".project")).is_ok_and(|project| Path::new(project.trim()) == project_root)
}

/// The version of the interpreter in `home`: the one its environment was made
/// with, else as its library's folder tells it.
fn version_of(home: &Path) -> Option<String> {
    let config = std::fs::read_to_string(home.join("pyvenv.cfg")).unwrap_or_default();
    let declared = config.lines().filter_map(|line| line.split_once('=')).find_map(|(key, value)| {
        // `venv` writes the first, `virtualenv` and uv the second.
        matches!(key.trim(), "version" | "version_info").then(|| release(value.trim()))
    });
    declared.or_else(|| entries(&home.join("lib")).iter().find_map(|folder| version_in_name(folder)))
}

/// `3.12.3` of `3.12.3.final.0`, as `virtualenv` writes it.
fn release(version: &str) -> String {
    version.split('.').take(3).collect::<Vec<_>>().join(".")
}

/// `3.12` of `python3.12`.
fn version_in_name(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_str()?;
    let version = name.strip_suffix(EXE_SUFFIX)?.strip_prefix("python")?;
    let is_version = version.contains('.') && version.split('.').all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()));
    is_version.then(|| version.to_string())
}

/// `python3` and `python3.12`, not `python3-config`; `python.exe` on Windows.
fn is_interpreter_name(program: &Path) -> bool {
    let name = program.file_name().and_then(|name| name.to_str());
    name == Some("python3") || (cfg!(windows) && name == Some("python.exe")) || version_in_name(program).is_some()
}

#[cfg(test)]
#[path = "environments_test.rs"]
mod environments_test;
