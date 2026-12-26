use super::*;

/// What Pylint 4.2.1 answered for this text, shortened.
const SOURCE: &str = "\u{e9} = \"x\"; y = undefined_name\n";
const REPORT: &str = r#"[
  {"type":"convention","line":1,"column":0,"endLine":null,"endColumn":null,"symbol":"missing-module-docstring","message":"Missing module docstring"},
  {"type":"error","line":1,"column":14,"endLine":1,"endColumn":28,"symbol":"undefined-variable","message":"Undefined variable 'undefined_name'"},
  {"type":"error","line":1,"column":5,"endLine":null,"endColumn":null,"symbol":"syntax-error","message":"Parsing failed"}
]"#;

#[test]
fn a_report_is_read() {
    let found = findings(SOURCE, REPORT, "").unwrap();
    assert_eq!(&SOURCE[found[1].range.clone()], "undefined_name");
    assert_eq!(found.iter().map(|finding| finding.severity == ProblemSeverity::Error).collect::<Vec<_>>(), [false, true, true]);
    assert_eq!(found.iter().map(|finding| finding.is_syntax).collect::<Vec<_>>(), [false, false, true]);
}

#[test]
fn a_file_left_out_has_no_problems_and_a_crash_is_told() {
    assert_eq!(findings("", "", ""), Ok(Vec::new()));
    assert_eq!(findings("", "", "usage: pylint [options]\npylint: error: no such option"), Err("usage: pylint [options]".to_string()));
}
