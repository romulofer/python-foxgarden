use super::*;

const SOURCE: &str = "def g(a: int) -> str:\n    return a\n\n\nx: str = f(\n    1)\n";

fn found(stdout: &str) -> Result<Vec<LintFinding>, String> {
    let command = CommandSpec::new("mypy", "/p").arg("/p/a.py");
    findings(&Linter { name: NAME.to_string(), command, reads_saved_file: true, fix_all: None }, SOURCE, stdout, "")
}

#[test]
fn only_what_is_in_the_file_is_read() {
    let report = "/p/b.py:2:17:2:17: error: Unsupported operand types  [operator]\n\
                  /p/a.py:2:12:2:12: error: Incompatible return value type (got \"int\", expected \"str\")  [return-value]\n\
                  /p/a.py:2:12:2:12: note: See the docs\n\
                  /p/a.py:5:10:6:6: error: Incompatible types in assignment  [assignment]\n";
    let found = found(report).unwrap();
    let texts: Vec<&str> = found.iter().map(|finding| &SOURCE[finding.range.clone()]).collect();
    assert_eq!(texts, ["a", "f(\n    1)"]);
    assert_eq!(found[0].message, "Incompatible return value type (got \"int\", expected \"str\")");
    assert_eq!(found[0].rule.as_deref(), Some("return-value"));
}

#[test]
fn a_file_without_problems_is_told_from_a_run_that_failed() {
    assert_eq!(found(""), Ok(Vec::new()));
    assert_eq!(found("usage: mypy [-h]"), Err("usage: mypy [-h]".to_string()));
}
