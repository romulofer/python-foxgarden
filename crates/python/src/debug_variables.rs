//! Which of a paused program's variables a place in the source names
//! (`Extension::debug_variable_path`).
//!
//! The debugger lists the variables of one frame and those of its module, by
//! name. So a name counts only when it means the same variable where the pointer
//! is as it does where that frame is paused: another function's `order` must not
//! be given this frame's value. Python tells that by the function a name is bound
//! in, anywhere in its body.

use fg_extension::{DebugVariablePath, Walk, walk_tree};
use tree_sitter::{Node, Tree};

pub(crate) fn variable_path(tree: &Tree, source: &str, byte: usize, paused_byte: usize) -> Option<DebugVariablePath> {
    let node = node_at(tree, byte)?;
    let paused = node_at(tree, paused_byte)?;
    let mut root = whole_name(node)?;
    let mut names = Vec::new();
    while root.kind() == "attribute" {
        names.push(text(root.child_by_field_name("attribute")?, source));
        root = root.child_by_field_name("object")?;
    }
    if root.kind() != "identifier" {
        return None;
    }
    let name = text(root, source);
    let scope = binding_scope(root, name, source);
    if scope != binding_scope(paused, name, source) {
        return None;
    }
    // A variable of a function around the paused one is there only if that one
    // uses it; without it the debugger would give the module's of that name.
    let frame = scope_of(paused);
    if scope != frame && scope.kind() != "module" && !mentions(frame, name, source) {
        return None;
    }
    names.push(name);
    Some(DebugVariablePath::listed(names.into_iter().rev()))
}

/// The smallest node over the character at `byte`.
fn node_at(tree: &Tree, byte: usize) -> Option<Node<'_>> {
    tree.root_node().descendant_for_byte_range(byte, byte + 1)
}

fn text<'a>(node: Node, source: &'a str) -> &'a str {
    &source[node.byte_range()]
}

/// The expression that ends in `node`'s name (`order.id` for its `id`); `None`
/// when `node` does not name a variable.
fn whole_name(node: Node) -> Option<Node> {
    if node.kind() != "identifier" {
        return None;
    }
    let parent = node.parent()?;
    let is = |field: &str| parent.child_by_field_name(field) == Some(node);
    match parent.kind() {
        "attribute" if is("attribute") => Some(parent),
        "keyword_argument" if is("name") => None,
        "function_definition" | "class_definition" if is("name") => None,
        "dotted_name" | "aliased_import" => None,
        _ => Some(node),
    }
}

fn is_scope(node: Node) -> bool {
    matches!(
        node.kind(),
        "module"
            | "function_definition"
            | "class_definition"
            | "lambda"
            | "list_comprehension"
            | "set_comprehension"
            | "dictionary_comprehension"
            | "generator_expression"
    )
}

/// The scope the code at `node` runs in. What a definition's header holds is
/// taken for its own, which only its parameters are: a default value is none of
/// the names a frame would list.
fn scope_of(node: Node) -> Node {
    let mut scope = node;
    while !is_scope(scope) {
        let Some(parent) = scope.parent() else { break };
        scope = parent;
    }
    scope
}

/// The scope whose variable `name` is at `node`; the module for one bound
/// nowhere, too.
fn binding_scope<'tree>(node: Node<'tree>, name: &str, source: &str) -> Node<'tree> {
    let innermost = scope_of(node);
    let mut scope = innermost;
    loop {
        // What a class body binds is not seen from its methods.
        let is_seen = scope == innermost || scope.kind() != "class_definition";
        match scope.parent() {
            None => return scope,
            Some(_) if is_seen && binds(scope, name, source) => return scope,
            Some(parent) => scope = scope_of(parent),
        }
    }
}

/// Whether `scope` itself, not one inside it, gives `name` a value.
fn binds(scope: Node, name: &str, source: &str) -> bool {
    let mut is_bound = false;
    let mut is_declared_elsewhere = false;
    walk_tree(scope, |node, depth| {
        if depth > 0 && is_scope(node) {
            // Its name is this scope's.
            is_bound |= node.child_by_field_name("name").is_some_and(|it| text(it, source) == name);
            return Walk::Skip;
        }
        match node.kind() {
            "global_statement" | "nonlocal_statement" => {
                is_declared_elsewhere |= holds(node, name, source);
                return if is_declared_elsewhere { Walk::Stop } else { Walk::Skip };
            }
            "assignment" | "augmented_assignment" | "for_statement" | "for_in_clause" => {
                is_bound |= node.child_by_field_name("left").is_some_and(|left| holds(left, name, source));
            }
            "named_expression" => is_bound |= node.child_by_field_name("name").is_some_and(|it| text(it, source) == name),
            "parameters" | "lambda_parameters" => {
                let mut cursor = node.walk();
                is_bound |= node.named_children(&mut cursor).any(|parameter| parameter_holds(parameter, name, source));
            }
            "as_pattern_target" | "case_pattern" => is_bound |= holds(node, name, source),
            "import_statement" | "import_from_statement" => is_bound |= imports(node, name, source),
            _ => {}
        }
        Walk::Descend
    });
    is_bound && !is_declared_elsewhere
}

/// Whether `name` is a variable in `pattern`, the target of an assignment:
/// neither the `a` nor the `b` of `a.b = 1` is one that this binds.
fn holds(pattern: Node, name: &str, source: &str) -> bool {
    let mut is_held = false;
    walk_tree(pattern, |node, _| match node.kind() {
        "attribute" | "subscript" | "dotted_name" if node.child_count() > 1 => Walk::Skip,
        "identifier" if text(node, source) == name => {
            is_held = true;
            Walk::Stop
        }
        _ => Walk::Descend,
    });
    is_held
}

/// Whether `parameter` is called `name`: `a`, `a=1`, `a: int`, `*a`.
fn parameter_holds(parameter: Node, name: &str, source: &str) -> bool {
    let named = parameter.child_by_field_name("name").or_else(|| match parameter.kind() {
        "typed_parameter" => parameter.named_child(0),
        _ => Some(parameter),
    });
    named.is_some_and(|named| holds(named, name, source))
}

/// `import a.b` binds `a`, `import a.b as c` and `from a import b as c` bind `c`.
fn imports(statement: Node, name: &str, source: &str) -> bool {
    let mut cursor = statement.walk();
    statement.children_by_field_name("name", &mut cursor).any(|imported| {
        let bound = imported.child_by_field_name("alias").or_else(|| imported.named_child(0));
        bound.is_some_and(|bound| text(bound, source) == name)
    })
}

fn mentions(scope: Node, name: &str, source: &str) -> bool {
    let mut is_mentioned = false;
    walk_tree(scope, |node, _| {
        is_mentioned |= node.kind() == "identifier" && text(node, source) == name;
        if is_mentioned { Walk::Stop } else { Walk::Descend }
    });
    is_mentioned
}

#[cfg(test)]
#[path = "debug_variables_test.rs"]
mod debug_variables_test;
