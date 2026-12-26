//! The classes a file declares, by the names its module gives them. Told from the
//! text, line by line, without a parse.

use std::path::Path;

use fg_extension::{FreeMember, MemberKind, TypeMember, Visibility};

/// Those outside of any function: `Orders`, and `Orders.Missing` inside it.
pub(crate) fn declared_types(path: &Path, source: &str) -> Vec<FreeMember> {
    let mut module = None;
    let mut found = Vec::new();
    // What the line is inside of: how far each is indented and, of a class, its name.
    let mut around: Vec<(usize, Option<&str>)> = Vec::new();
    for line in source.lines() {
        let code = line.trim_start();
        // The bracket that ends the parameters of a function does not end it.
        if code.is_empty() || code.starts_with(['#', ')', ']', '}']) {
            continue;
        }
        let indent = line.len() - code.len();
        around.retain(|(outer, _)| *outer < indent);
        let word = code.split(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or_default();
        if !matches!(word, "class" | "def" | "async") {
            continue;
        }
        let name = (word == "class").then(|| class_name(code)).flatten();
        around.push((indent, name));
        let Some(names) = around.iter().map(|(_, name)| *name).collect::<Option<Vec<_>>>() else { continue };
        let module = module.get_or_insert_with(|| module_of(path));
        found.push(class(names[names.len() - 1], format!("{module}.{}", names.join("."))));
    }
    found
}

/// The name in `class Missing(LookupError):`. `None` for a line of prose.
fn class_name(code: &str) -> Option<&str> {
    let rest = code.strip_prefix("class")?.trim_start();
    let end = rest.find(|c: char| !c.is_alphanumeric() && c != '_').unwrap_or(rest.len());
    let (name, after) = rest.split_at(end);
    let is_declared = after.trim_start().starts_with([':', '(', '[']);
    (is_declared && name.starts_with(|c: char| !c.is_numeric())).then_some(name)
}

/// What the module at `path` is imported as from the folder its outermost package
/// is in: `shop.orders`.
fn module_of(path: &Path) -> String {
    let mut parts = vec![path.file_stem().unwrap_or_default().to_string_lossy().into_owned()];
    for folder in path.ancestors().skip(1).take_while(|folder| is_package(folder)) {
        parts.push(folder.file_name().unwrap_or_default().to_string_lossy().into_owned());
    }
    if parts.len() > 1 && parts[0] == "__init__" {
        parts.remove(0);
    }
    parts.reverse();
    parts.join(".")
}

/// Whether `folder` is a package, one of stubs included.
fn is_package(folder: &Path) -> bool {
    ["__init__.py", "__init__.pyi"].iter().any(|file| folder.join(file).is_file())
}

fn class(name: &str, qualified_name: String) -> FreeMember {
    FreeMember {
        member: TypeMember {
            name: name.to_string(),
            kind: MemberKind::Type,
            type_text: String::new(),
            params: Vec::new(),
            read_only: true,
            is_common: false,
            lambda: None,
        },
        extends: Vec::new(),
        receiver: String::new(),
        type_parameters: Vec::new(),
        qualified_name,
        visibility: Visibility::Everywhere,
        holder: None,
    }
}

#[cfg(test)]
#[path = "declared_types_test.rs"]
mod declared_types_test;
