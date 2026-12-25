use super::*;

fn names(path: &Path, source: &str) -> Vec<String> {
    declared_types(path, source).into_iter().map(|free| free.qualified_name).collect()
}

#[test]
fn classes_are_named_by_the_packages_their_file_is_in() {
    let dir = tempfile::tempdir().unwrap();
    let shop = dir.path().join("src/shop/api");
    std::fs::create_dir_all(&shop).unwrap();
    for package in [&shop, shop.parent().unwrap()] {
        std::fs::write(package.join("__init__.py"), "").unwrap();
    }
    assert_eq!(names(&shop.join("orders.py"), "class Missing(LookupError): ...\n"), ["shop.api.orders.Missing"]);
    assert_eq!(names(&shop.join("__init__.py"), "class Missing(LookupError): ...\n"), ["shop.api.Missing"]);
    assert_eq!(names(&dir.path().join("src/app.py"), "class Missing(LookupError): ...\n"), ["app.Missing"]);
}

#[test]
fn a_class_inside_another_has_its_name_and_one_of_a_function_none() {
    let source = r#""""Some words.

class of things, in prose.
"""

class Orders:
    class Missing(LookupError):
        def __str__(self):
            class Local(Exception): pass

    async def find(self): ...

    class Late[T] (Exception):
        pass


def make(
    a,
):
    class Local(Exception): ...

if True:
    class Guarded(Exception): ...
classes = 3
"#;
    assert_eq!(names(Path::new("/p/a.py"), source), ["a.Orders", "a.Orders.Missing", "a.Orders.Late", "a.Guarded"]);
    assert!(names(Path::new("/p/a.py"), "x = 1\n").is_empty());
}
