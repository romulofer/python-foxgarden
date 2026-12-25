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
    let program = || linter_in(root, &file, &on_path).map(|linter| linter.command.program);
    assert_eq!(program(), None, "one on the path says nothing of the project");
    std::fs::write(root.join("pyproject.toml"), "[tool.ruff.lint]\nselect = [\"E\"]\n").unwrap();
    assert_eq!(program(), Some(of_path));

    std::fs::remove_file(root.join("pyproject.toml")).unwrap();
    let own = install(root, "ruff");
    let linter = linter_in(root, &file, &on_path).unwrap();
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
    let found = findings(SOURCE, REPORT, "").unwrap();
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
    assert_eq!(findings("", "", stderr), Err("Failed to parse /p/ruff.toml: TOML parse error at line 1, column 8".to_string()));
    let stderr = "warning: something is old\nerror: unexpected argument '--output-format' found\n";
    assert_eq!(findings("", "", stderr), Err("unexpected argument '--output-format' found".to_string()));
    assert_eq!(findings("", "[]", ""), Ok(Vec::new()));
}
