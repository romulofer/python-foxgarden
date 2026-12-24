use super::*;

const REPORT: &str = r#"<?xml version="1.0" encoding="utf-8"?><testsuites name="pytest tests"><testsuite name="pytest" errors="1" failures="1" skipped="1" tests="4" time="0.05"><testcase classname="test_calc.TestCalc" name="test_adds" time="0.001" /><testcase classname="test_calc.TestCalc" name="test_subtracts" time="0.001"><failure message="assert 1 == 2">self = &lt;test_calc.TestCalc object&gt;

    def test_subtracts(self):
&gt;       assert 1 == 2
E       assert 1 == 2

test_calc.py:9: AssertionError</failure></testcase><testcase classname="test_calc" name="test_fixture" time="0.000"><error message="failed on setup with &quot;KeyError&quot;">KeyError: 'x'</error></testcase><testcase classname="test_calc" name="test_later" time="0.000"><skipped type="pytest.skip" message="not yet">test_calc.py:14: not yet</skipped></testcase></testsuite></testsuites>"#;

fn find<'a>(cases: &'a [TestCase], name: &str) -> &'a TestCase {
    cases.iter().find(|case| case.name == name).unwrap_or_else(|| panic!("no case {name}: {cases:?}"))
}

#[test]
fn every_test_case_is_read_with_its_class_and_outcome() {
    let cases = parse(REPORT).unwrap();
    assert_eq!(cases.len(), 4);
    let adds = find(&cases, "test_adds");
    assert_eq!((adds.classname.as_str(), adds.outcome, adds.detail.as_deref()), ("test_calc.TestCalc", TestOutcome::Passed, None));
    assert_eq!(find(&cases, "test_subtracts").outcome, TestOutcome::Failed);
    assert_eq!(find(&cases, "test_fixture").outcome, TestOutcome::Errored);
    assert_eq!(find(&cases, "test_later").outcome, TestOutcome::Skipped);
}

#[test]
fn a_failure_keeps_its_message_and_traceback() {
    let cases = parse(REPORT).unwrap();
    let detail = find(&cases, "test_subtracts").detail.as_deref().unwrap();
    assert!(detail.starts_with("assert 1 == 2\nself = <test_calc.TestCalc object>"), "{detail}");
    assert!(detail.contains("test_calc.py:9: AssertionError"), "{detail}");
}

#[test]
fn an_error_keeps_its_unescaped_message_and_text() {
    let cases = parse(REPORT).unwrap();
    assert_eq!(find(&cases, "test_fixture").detail.as_deref(), Some("failed on setup with \"KeyError\"\nKeyError: 'x'"));
}

#[test]
fn a_skipped_case_has_no_detail() {
    assert_eq!(find(&parse(REPORT).unwrap(), "test_later").detail, None);
}

#[test]
fn a_self_closing_failure_keeps_its_message() {
    let xml = r#"<testsuite><testcase classname="t" name="a"><failure message="boom"/></testcase><testcase classname="t" name="b"/></testsuite>"#;
    let cases = parse(xml).unwrap();
    assert_eq!((cases[0].outcome, cases[0].detail.as_deref()), (TestOutcome::Failed, Some("boom")));
    assert_eq!(cases[1].outcome, TestOutcome::Passed);
}

#[test]
fn no_report_means_no_results() {
    let dir = tempfile::tempdir().unwrap();
    assert!(results(dir.path()).is_empty());
}

#[test]
fn a_report_that_is_not_xml_means_no_results() {
    let dir = tempfile::tempdir().unwrap();
    let path = report_path(dir.path());
    std::fs::write(&path, "<testsuite><testcase").unwrap();
    assert!(results(dir.path()).is_empty());
    std::fs::remove_file(path).unwrap();
}

#[test]
fn the_report_a_run_wrote_is_read_back_from_the_project() {
    let dir = tempfile::tempdir().unwrap();
    let path = report_path(dir.path());
    std::fs::write(&path, REPORT).unwrap();
    assert_eq!(results(dir.path()).len(), 4);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn each_project_has_a_report_of_its_own() {
    assert_ne!(report_path(Path::new("/a")), report_path(Path::new("/b")));
    assert_eq!(report_path(Path::new("/a")), report_path(Path::new("/a")));
}

fn failed(detail: &str) -> TestCase {
    TestCase {
        classname: "test_calc.TestCalc".to_string(),
        name: "test_subtracts".to_string(),
        outcome: TestOutcome::Failed,
        detail: Some(detail.to_string()),
    }
}

#[test]
fn a_failure_jumps_to_the_test_frame_of_its_traceback() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("test_calc.py"), "").unwrap();
    std::fs::write(dir.path().join("calc.py"), "").unwrap();
    let case = failed("boom\n    def test_subtracts():\n>       sub(1)\n\ntest_calc.py:7: \ncalc.py:3: in sub\n    raise ValueError\nE   ValueError\n");
    let at = failure_location(dir.path(), &case).unwrap();
    assert_eq!((at.path, at.line), (dir.path().join("test_calc.py"), 7));
}

#[test]
fn a_frame_in_a_file_outside_the_project_is_skipped() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("test_calc.py"), "").unwrap();
    let case = failed("/usr/lib/python3/site.py:9: Boom\ntest_calc.py:12: AssertionError");
    let at = failure_location(dir.path(), &case).unwrap();
    assert_eq!((at.path, at.line), (dir.path().join("test_calc.py"), 12));
}

#[test]
fn a_failure_with_no_frame_has_no_location() {
    let dir = tempfile::tempdir().unwrap();
    assert!(failure_location(dir.path(), &failed("assert 1 == 2")).is_none());
    let mut passed = failed("");
    passed.detail = None;
    assert!(failure_location(dir.path(), &passed).is_none());
}

#[test]
fn a_frame_in_a_file_that_is_gone_has_no_location() {
    let dir = tempfile::tempdir().unwrap();
    assert!(failure_location(dir.path(), &failed("test_gone.py:4: AssertionError")).is_none());
}

#[test]
fn failed_tests_are_named_by_their_node_ids() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("tests")).unwrap();
    std::fs::write(dir.path().join("tests/test_calc.py"), "").unwrap();
    let case = |classname: &str, name: &str| TestCase {
        classname: classname.to_string(),
        name: name.to_string(),
        outcome: TestOutcome::Failed,
        detail: None,
    };
    let (alone, in_a_class) = (case("tests.test_calc", "test_one[a.b]"), case("tests.test_calc.TestAdd", "test_two"));
    assert_eq!(
        failed_filter(dir.path(), &[&alone, &in_a_class]).as_deref(),
        Some("tests/test_calc.py::test_one[a.b]\ntests/test_calc.py::TestAdd::test_two")
    );
    assert_eq!(failed_filter(dir.path(), &[&alone, &case("gone.test_x", "test_y")]), None);
    assert_eq!(failed_filter(dir.path(), &[]), None);
}
