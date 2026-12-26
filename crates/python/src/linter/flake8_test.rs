use super::*;

/// What Flake8 7.5.0 answered for this text.
const SOURCE: &str = "import os\n\n\ndef g():\n    \u{e9} = \"x\"; y = undefined_name\n";
const REPORT: &str = "1:1: F401 'os' imported but unused\n5:12: E702 multiple statements on one line (semicolon)\n5:19: F821 undefined name 'undefined_name'\n";

#[test]
fn a_report_is_read_by_the_columns_of_each_plugin() {
    let found = findings(SOURCE, REPORT, "").unwrap();
    let texts: Vec<&str> = found.iter().map(|finding| &SOURCE[finding.range.start..]).collect();
    assert!(texts[0].starts_with("import"));
    assert!(texts[1].starts_with("; y"));
    assert_eq!(&SOURCE[found[2].range.clone()], "undefined_name");
    assert_eq!((found[2].severity, found[0].severity), (ProblemSeverity::Error, ProblemSeverity::Warning));
    assert_eq!(found[2].rule.as_deref(), Some("F821"));
}

#[test]
fn a_wrong_configuration_is_told_by_the_last_line_of_the_traceback() {
    let stderr = "Traceback (most recent call last):\n  File \"x\"\nValueError: invalid literal for int() with base 10: 'abc'\n";
    assert_eq!(findings("", "", stderr), Err("ValueError: invalid literal for int() with base 10: 'abc'".to_string()));
    assert_eq!(findings("", "", ""), Ok(Vec::new()));
}
