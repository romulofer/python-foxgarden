use super::*;

const SOURCE: &str = r#"import json as js
import os.path

total = 0
order = None


class Order:
    kind = "web"

    def __init__(self, id, *items, note="n", rate: float = 1.0):
        self.id = id
        self.items = items

    def add(self, extra):
        global total
        total = extra
        for index, (left, right) in enumerate(self.items):
            with open(left) as handle:
                print(handle, kind, total)
        return self.id


def outer(order):
    count = 1
    unused = 2

    def inner(step):
        return count + step

    try:
        total = [order.id for order in order.items]
    except ValueError as error:
        print(error)
    return inner(count, step=1), js.dumps(order.customer.name), os.path.sep


def other(order):
    outer(order)
"#;

/// The path from a frame paused on the line that starts with `paused` to the
/// name `at` ends in, whose first place in the source is meant.
fn path(at: &str, paused: &str) -> Option<String> {
    let mut parser = tree_sitter::Parser::new();
    parser.set_language(&tree_sitter_python::LANGUAGE.into()).unwrap();
    let tree = parser.parse(SOURCE, None).unwrap();
    assert!(!tree.root_node().has_error());
    let byte = SOURCE.find(at).unwrap() + at.len() - 1;
    let paused = SOURCE.find(paused).unwrap();
    let path = variable_path(&tree, SOURCE, byte, paused)?;
    Some(path.steps.iter().map(|step| step.written.as_str()).collect::<Vec<_>>().join("."))
}

const IN_ADD: &str = "return self.id";
const IN_OUTER: &str = "return inner(";
const IN_INNER: &str = "return count";
const IN_MODULE: &str = "order = None";

#[test]
fn a_functions_own_variables_are_found_however_they_are_bound() {
    for (at, found) in [
        ("return self.id", "self.id"),
        ("enumerate(self.items", "self.items"),
        ("def add(self, extra", "extra"),
        ("for index", "index"),
        ("(left, right", "right"),
        ("print(handle", "handle"),
    ] {
        assert_eq!(path(at, IN_ADD).as_deref(), Some(found), "{at}");
    }
    assert_eq!(path("dumps(order.customer.name", IN_OUTER).as_deref(), Some("order.customer.name"));
    assert_eq!(path("dumps(order.customer", IN_OUTER).as_deref(), Some("order.customer"));
    assert_eq!(path("print(error", IN_OUTER).as_deref(), Some("error"));
    for parameter in ["(self, id", "*items", "note", "rate"] {
        assert!(path(parameter, "self.id = id").is_some(), "{parameter}");
    }
}

#[test]
fn a_variable_of_the_same_name_elsewhere_is_not_the_frames() {
    // `outer`'s own `total`, `order` and `count` against the module's and others'.
    assert_eq!(path("outer(order", IN_MODULE), None);
    assert_eq!(path("def other(order", IN_OUTER), None);
    assert_eq!(path("return self.id", "self.id = id"), None, "another method's `self`");
    assert_eq!(path("        total", IN_OUTER), None, "the module's, which `add` declares");
    assert_eq!(path("total", IN_OUTER), None);
    // A comprehension's variable is its own.
    assert_eq!(path("[order.id for order", IN_OUTER), None);
}

#[test]
fn the_modules_variables_are_found_where_nothing_hides_them() {
    assert_eq!(path("total", IN_ADD).as_deref(), Some("total"));
    assert_eq!(path("total", IN_MODULE).as_deref(), Some("total"));
    assert_eq!(path("js.dumps", IN_OUTER).as_deref(), Some("js.dumps"));
    // The class's `kind` is not what its method names.
    assert_eq!(path("print(handle, kind", IN_ADD).as_deref(), Some("kind"));
    assert_eq!(path("    kind", IN_ADD), None);
}

#[test]
fn an_enclosing_functions_variable_is_found_only_where_it_is_captured() {
    assert_eq!(path("return count", IN_INNER).as_deref(), Some("count"));
    assert_eq!(path("    count", IN_INNER).as_deref(), Some("count"));
    assert_eq!(path("unused", IN_INNER), None);
}

#[test]
fn what_names_no_variable_has_no_path() {
    for at in ["def outer", "class Order", "step=", "import json", "import os.path", "return", "ValueError as error:\n        print("] {
        assert_eq!(path(at, IN_OUTER), None, "{at}");
    }
}
