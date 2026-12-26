use super::*;

fn files(template: &str, name: &str) -> Option<Vec<(PathBuf, String)>> {
    scaffold_files(&ScaffoldSpec {
        build_tool_id: PYTHON_TOOL.to_string(),
        language_id: PYTHON.to_string(),
        template_id: template.to_string(),
        name: name.to_string(),
        namespace: String::new(),
        runtime_version: None,
    })
}

#[test]
fn every_template_offered_has_its_files() {
    for template in contributions() {
        let files = files(&template.template_id, "My shop!").unwrap();
        let text = |name: &str| &files.iter().find(|(path, _)| path.as_path() == std::path::Path::new(name)).unwrap().1;
        assert!(text("pyproject.toml").contains("name = \"My-shop\"\n"));
        assert!(text("main.py").contains("__main__") && text("tests/test_main.py").contains("from main import"));
        assert!(text("requirements.txt").contains("pytest"));
    }
    assert_eq!(files("django", "a"), None);
}

/// `FOXGARDEN_PYTHON_TEMPLATES`: a virtual environment with the packages of every
/// `requirements.txt`.
#[test]
#[ignore = "needs a Python with Flask and FastAPI"]
fn the_tests_of_each_new_project_pass() {
    let environment = PathBuf::from(std::env::var_os("FOXGARDEN_PYTHON_TEMPLATES").expect("FOXGARDEN_PYTHON_TEMPLATES"));
    for template in contributions() {
        let dir = tempfile::tempdir().unwrap();
        for (path, text) in files(&template.template_id, "shop").unwrap() {
            let path = dir.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let output = std::process::Command::new(environment.join("bin/python")).args(["-m", "pytest", "-q"]).current_dir(dir.path()).output().unwrap();
        let said = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success() && said.contains("1 passed"), "{}: {said}", template.template_id);
    }
}
