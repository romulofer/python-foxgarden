use super::*;

fn install(root: &Path, name: &str) -> PathBuf {
    let bin = root.join(if cfg!(windows) { ".venv/Scripts" } else { ".venv/bin" });
    std::fs::create_dir_all(&bin).unwrap();
    let program = |name: &str| bin.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
    std::fs::write(program("python"), "").unwrap();
    std::fs::write(program(name), "").unwrap();
    program(name)
}

#[test]
fn a_project_is_checked_by_the_ruff_it_has_or_configures() {
    let elsewhere = tempfile::tempdir().unwrap();
    let on_path = [elsewhere.path().to_path_buf()];
    let of_path = elsewhere.path().join(format!("ruff{}", std::env::consts::EXE_SUFFIX));
    std::fs::write(&of_path, "").unwrap();
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let file = root.join("app/a.py");
    let program = || ruff_in(root, &file, &on_path).map(|linter| linter.command.program);
    assert_eq!(program(), None, "one on the path says nothing of the project");
    std::fs::write(root.join("pyproject.toml"), "[tool.ruff.lint]\nselect = [\"E\"]\n").unwrap();
    assert_eq!(program(), Some(of_path));

    std::fs::remove_file(root.join("pyproject.toml")).unwrap();
    let own = install(root, "ruff");
    let linter = ruff_in(root, &file, &on_path).unwrap();
    assert_eq!((linter.name.as_str(), linter.command.program, linter.command.cwd.as_path()), ("Ruff", own, root));
    let expected = ["check", "--force-exclude", "--output-format", "json", "--stdin-filename", file.to_str().unwrap(), "-"];
    assert_eq!(linter.command.args, expected);
}

/// What Ruff 0.17.8 answered for this text, shortened.
const SOURCE: &str = "import os\ns = \"é😀\"; x = f\"a\"\nprint(y)";
const REPORT: &str = r#"[
  {"code":"F401","location":{"column":8,"row":1},"end_location":{"column":10,"row":1},"message":"`os` imported but unused","severity":"error",
   "fix":{"applicability":"safe","message":"Remove unused import: `os`","edits":[{"content":"","location":{"column":1,"row":1},"end_location":{"column":1,"row":2}}]}},
  {"code":"F541","location":{"column":15,"row":2},"end_location":{"column":19,"row":2},"message":"f-string without any placeholders","severity":"error",
   "fix":{"applicability":"unsafe","message":"Remove extraneous `f` prefix","edits":[{"content":"\"a\"","location":{"column":15,"row":2},"end_location":{"column":19,"row":2}}]}},
  {"code":"F821","location":{"column":7,"row":3},"end_location":{"column":8,"row":3},"message":"Undefined name `y`","fix":null},
  {"code":"W292","location":{"column":9,"row":3},"end_location":{"column":9,"row":3},"message":"No newline at end of file",
   "fix":{"applicability":"display","message":"Add trailing newline","edits":[{"content":"\n","location":{"column":9,"row":3},"end_location":{"column":9,"row":3}}]}},
  {"code":null,"location":{"column":1,"row":9},"end_location":{"column":1,"row":9},"message":"SyntaxError: unexpected EOF","fix":null}
]"#;

#[test]
fn a_report_is_read_with_its_fixes() {
    let found = ruff_findings(SOURCE, REPORT, "").unwrap();
    let texts: Vec<&str> = found.iter().map(|finding| &SOURCE[finding.range.clone()]).collect();
    assert_eq!(texts, ["os", "f\"a\"", "y", "", ""]);
    assert_eq!(found[4].range, SOURCE.len()..SOURCE.len());
    let errors: Vec<bool> = found.iter().map(|finding| finding.severity == ProblemSeverity::Error).collect();
    assert_eq!(errors, [false, false, true, false, true]);
    assert_eq!(found.iter().map(|finding| finding.is_syntax).collect::<Vec<_>>(), [false, false, false, false, true]);
    assert_eq!((found[0].rule.as_deref(), found[4].rule.as_deref()), (Some("F401"), None));

    let fixes: Vec<_> = found.iter().flat_map(|finding| &finding.fixes).collect();
    let [import, prefix] = fixes.as_slice() else { panic!("{fixes:?}") };
    assert_eq!((import.title.as_deref(), import.is_automatic), (Some("Remove unused import: `os`"), true));
    assert_eq!(&SOURCE[import.edits[0].start..import.edits[0].end], "import os\n");
    assert!(!prefix.is_automatic, "it may change what the code does");
}

#[test]
fn a_ruff_that_could_not_check_the_file_says_why() {
    let stderr = "ruff failed\n  Cause: Failed to parse /p/ruff.toml\n  Cause: TOML parse error at line 1, column 8\n  |\n";
    assert_eq!(ruff_findings("", "", stderr), Err("Failed to parse /p/ruff.toml: TOML parse error at line 1, column 8".to_string()));
    let stderr = "warning: something is old\nerror: unexpected argument '--output-format' found\n";
    assert_eq!(ruff_findings("", "", stderr), Err("unexpected argument '--output-format' found".to_string()));
    assert_eq!(ruff_findings("", "[]", ""), Ok(Vec::new()));
}

#[test]
fn a_linter_starts_where_it_is_configured() {
    let dir = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    let on_path = [elsewhere.path().to_path_buf()];
    for name in ["flake8", "pylint", "mypy"] {
        std::fs::write(elsewhere.path().join(format!("{name}{}", std::env::consts::EXE_SUFFIX)), "").unwrap();
    }
    let api = dir.path().join("api");
    std::fs::create_dir(&api).unwrap();
    let file = api.join("a.py");
    let folder = |linter: fn(&Path, &Path, &[PathBuf]) -> Option<Linter>| linter(dir.path(), &file, &on_path).map(|linter| linter.command.cwd);
    assert_eq!((folder(flake8::linter), folder(pylint::linter), folder(mypy::linter)), (None, None, None));

    std::fs::write(dir.path().join("setup.cfg"), "[flake8]\nmax-line-length = 100\n").unwrap();
    std::fs::write(api.join("pyproject.toml"), "[tool.pylint.main]\n\n[tool.mypy]\nstrict = true\n").unwrap();
    assert_eq!(folder(flake8::linter), Some(dir.path().to_path_buf()));
    assert_eq!((folder(pylint::linter), folder(mypy::linter)), (Some(api.clone()), Some(api)));
}

/// `FOXGARDEN_PYTHON_LINTERS` is the folder with their programs.
#[test]
#[ignore = "needs Flake8, Pylint and mypy; set FOXGARDEN_PYTHON_LINTERS to the folder of their programs"]
fn the_real_linters_find_a_name_that_is_not_there() {
    use std::io::Write;
    use std::process::Stdio;
    let on_path = [PathBuf::from(std::env::var("FOXGARDEN_PYTHON_LINTERS").unwrap())];
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("setup.cfg"), "[flake8]\n[mypy]\n[pylint.main]\n").unwrap();
    let source = "x = 1\ny = undefined_name\n";
    let file = dir.path().join("a.py");
    std::fs::write(&file, source).unwrap();
    for linter in [flake8::linter, pylint::linter, mypy::linter] {
        let linter = linter(dir.path(), &file, &on_path).unwrap();
        let mut child = linter.command.to_command().stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let _ = child.stdin.take().unwrap().write_all(source.as_bytes());
        let output = child.wait_with_output().unwrap();
        let found = findings(&linter, source, &String::from_utf8_lossy(&output.stdout), &String::from_utf8_lossy(&output.stderr)).unwrap();
        let error = found.iter().find(|finding| finding.severity == ProblemSeverity::Error).unwrap_or_else(|| panic!("{}: {found:?}", linter.name));
        assert_eq!(&source[error.range.clone()], "undefined_name", "{}", linter.name);
    }
}
