//! Reading the JUnit-XML report pytest writes with `--junitxml`.
//!
//! One `<testcase classname="" name="">` per test, with a nested `<failure>`
//! (a failed assertion), `<error>` (an exception outside the assertions, or in
//! a fixture) or `<skipped>` (a skip, and an expected failure) marking
//! anything that is not a plain pass. A failure's message is its attribute;
//! its text is the traceback.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use fg_extension::{TestCase, TestFailureLocation, TestOutcome};
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

/// The file a test run is asked to write its report to: one per project, in
/// the system's temporary directory, so a run leaves nothing in the project
/// for version control to show.
pub(crate) fn report_path(project_root: &Path) -> PathBuf {
    let mut hasher = DefaultHasher::new();
    project_root.hash(&mut hasher);
    std::env::temp_dir().join(format!("foxgarden-pytest-{:016x}.xml", hasher.finish()))
}

/// The test cases of the last run's report, or none when the run wrote no
/// report (pytest missing from the interpreter) or one that is not XML.
pub(crate) fn results(project_root: &Path) -> Vec<TestCase> {
    std::fs::read_to_string(report_path(project_root)).ok().and_then(|xml| parse(&xml).ok()).unwrap_or_default()
}

/// Where `case` failed: the first frame of its traceback that points into a
/// file of the project. pytest ends each frame with `path:line: reason`
/// (the path relative to the directory it ran in, the project root), so the
/// first such line is the test itself and the later ones are what it called.
pub(crate) fn failure_location(project_root: &Path, case: &TestCase) -> Option<TestFailureLocation> {
    case.detail.as_deref()?.lines().find_map(|line| {
        let (file, rest) = line.split_once(".py:")?;
        let (number, reason) = rest.split_once(':')?;
        let line = number.parse::<usize>().ok().filter(|&line| line > 0)?;
        // A frame's reason follows its colon; a stray `x.py:3:` inside a
        // message has no space after it.
        reason.starts_with(' ').then_some(())?;
        let path = project_root.join(format!("{file}.py"));
        path.is_file().then_some(TestFailureLocation { path, line })
    })
}

/// The pytest node ids, one a line, of `failed`: `tests.test_calc.TestAdd` and
/// `test_one[2]` are `tests/test_calc.py::TestAdd::test_one[2]`. `None` when a
/// test's file is not found.
pub(crate) fn failed_filter(project_root: &Path, failed: &[&TestCase]) -> Option<String> {
    let mut ids = Vec::new();
    for case in failed {
        let parts: Vec<&str> = case.classname.split('.').collect();
        let (file, classes) = (1..=parts.len()).rev().find_map(|end| {
            let file = format!("{}.py", parts[..end].join("/"));
            project_root.join(&file).is_file().then_some((file, &parts[end..]))
        })?;
        let id = [&[file.as_str()], classes, &[case.name.as_str()]].concat().join("::");
        if id.contains(['\n', '\r']) {
            return None;
        }
        ids.push(id);
    }
    (!ids.is_empty()).then(|| ids.join("\n"))
}

/// Parses one report. Pure.
pub(crate) fn parse(xml: &str) -> Result<Vec<TestCase>, String> {
    let mut reader = Reader::from_str(xml);
    let mut cases = Vec::new();
    let mut pending: Option<TestCase> = None;
    let mut reading_detail = false;
    let mut trace = String::new();
    loop {
        match reader.read_event().map_err(|e| e.to_string())? {
            Event::Eof => break,
            Event::Empty(e) if e.local_name().as_ref() == b"testcase" => cases.push(open_case(&e)?),
            Event::Start(e) if e.local_name().as_ref() == b"testcase" => pending = Some(open_case(&e)?),
            Event::Start(e) if pending.is_some() => reading_detail = mark(pending.as_mut(), &e),
            Event::Empty(e) if pending.is_some() => {
                mark(pending.as_mut(), &e);
            }
            Event::Text(text) if reading_detail => trace.push_str(&text.decode().map_err(|e| e.to_string())?),
            Event::CData(text) if reading_detail => trace.push_str(&text.decode().map_err(|e| e.to_string())?),
            // `&lt;`, `&gt;`, `&amp;`, `&#10;` arrive as events of their own, between the pieces of text.
            Event::GeneralRef(reference) if reading_detail => match reference.resolve_char_ref().map_err(|e| e.to_string())? {
                Some(ch) => trace.push(ch),
                None => match reference.decode().map_err(|e| e.to_string())?.as_ref() {
                    "lt" => trace.push('<'),
                    "gt" => trace.push('>'),
                    "amp" => trace.push('&'),
                    "quot" => trace.push('"'),
                    "apos" => trace.push('\''),
                    _ => {}
                },
            },
            Event::End(e) if matches!(e.local_name().as_ref(), b"failure" | b"error") => {
                reading_detail = false;
                if let Some(detail) = pending.as_mut().and_then(|case| case.detail.as_mut()) {
                    if !detail.is_empty() && !trace.is_empty() {
                        detail.push('\n');
                    }
                    detail.push_str(&trace);
                }
                trace.clear();
            }
            Event::End(e) if e.local_name().as_ref() == b"testcase" => cases.extend(pending.take()),
            _ => {}
        }
    }
    Ok(cases)
}

/// Records the outcome `element` (`<failure>`, `<error>`, `<skipped>`) gives
/// the pending case, if it is one. Whether the element's text is the detail.
fn mark(case: Option<&mut TestCase>, element: &BytesStart) -> bool {
    let outcome = match element.local_name().as_ref() {
        b"failure" => TestOutcome::Failed,
        b"error" => TestOutcome::Errored,
        b"skipped" => TestOutcome::Skipped,
        _ => return false,
    };
    let Some(case) = case else { return false };
    case.outcome = outcome;
    let reports = outcome != TestOutcome::Skipped;
    case.detail = reports.then(|| attribute(element, b"message").unwrap_or_default());
    reports
}

fn open_case(element: &BytesStart) -> Result<TestCase, String> {
    Ok(TestCase {
        classname: attribute(element, b"classname").unwrap_or_default(),
        name: attribute(element, b"name").unwrap_or_default(),
        outcome: TestOutcome::Passed,
        detail: None,
    })
}

fn attribute(element: &BytesStart, key: &[u8]) -> Option<String> {
    element.attributes().flatten().find(|attr| attr.key.as_ref() == key).and_then(|attr| attr.unescape_value().ok()).map(|value| value.into_owned())
}

#[cfg(test)]
#[path = "junit_test.rs"]
mod junit_test;
