use super::*;

/// `name` as a program in the environment at `root/.venv`, which has an
/// interpreter too.
fn install(root: &Path, name: &str) -> PathBuf {
    let bin = root.join(if cfg!(windows) { ".venv/Scripts" } else { ".venv/bin" });
    std::fs::create_dir_all(&bin).unwrap();
    let program = |name: &str| bin.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
    std::fs::write(program("python"), "").unwrap();
    std::fs::write(program(name), "").unwrap();
    program(name)
}

fn program(root: &Path, file: &str, on_path: &[PathBuf]) -> Option<Result<PathBuf, String>> {
    formatter_in(root, &root.join(file), on_path).map(|answer| answer.map(|command| command.program))
}

#[test]
fn the_one_in_the_environment_formats_a_project_that_configures_none() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    assert_eq!(program(root, "a.py", &[]), None);
    let black = install(root, "black");
    assert_eq!(program(root, "a.py", &[]), Some(Ok(black)));
    let ruff = install(root, "ruff");
    let command = formatter_in(root, &root.join("a.py"), &[]).unwrap().unwrap();
    assert_eq!((command.program, command.cwd.as_path()), (ruff, root));
    assert_eq!(command.args, ["format", "--force-exclude", "--stdin-filename", root.join("a.py").to_str().unwrap(), "-"]);
}

#[test]
fn the_one_the_project_configures_wins() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let (ruff, black) = (install(root, "ruff"), install(root, "black"));
    for (config, expected) in [
        ("[tool.black]\nline-length = 100\n", &black),
        ("[tool.black]\n[tool.ruff.lint]\nselect = [\"E\"]\n", &black),
        ("[tool.ruff]\n", &ruff),
        ("[tool.black]\n[tool.ruff.format]\n", &ruff),
        ("[tool.blacker]\n", &ruff),
    ] {
        std::fs::write(root.join("pyproject.toml"), config).unwrap();
        assert_eq!(program(root, "a.py", &[]).unwrap().as_ref(), Ok(expected), "{config}");
    }
}

#[test]
fn the_configuration_nearest_to_the_file_counts() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let (ruff, black) = (install(root, "ruff"), install(root, "black"));
    std::fs::create_dir_all(root.join("api/src")).unwrap();
    std::fs::write(root.join("pyproject.toml"), "[tool.black]\n").unwrap();
    std::fs::write(root.join("api/ruff.toml"), "").unwrap();
    assert_eq!(program(root, "api/src/a.py", &[]), Some(Ok(ruff)));
    assert_eq!(program(root, "a.py", &[]), Some(Ok(black)));
}

#[test]
fn the_path_is_looked_in_only_for_the_configured_one() {
    let dir = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    let ruff = install(elsewhere.path(), "ruff");
    let on_path = [ruff.parent().unwrap().to_path_buf()];
    let root = dir.path();
    assert_eq!(program(root, "a.py", &on_path), None);

    std::fs::write(root.join("ruff.toml"), "").unwrap();
    assert_eq!(program(root, "a.py", &on_path), Some(Ok(ruff)));
    assert!(program(root, "a.py", &[]).unwrap().unwrap_err().contains("ruff"));
}
