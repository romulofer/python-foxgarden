//! The new-project templates: a plain program, and a service on Flask or FastAPI.

use std::path::PathBuf;

use fg_extension::{LocalizedText, ScaffoldContribution, ScaffoldSpec};

use crate::{PYTHON, PYTHON_TOOL};

const FLASK: &str = "flask";
const FASTAPI: &str = "fastapi";

const GITIGNORE: &str = "__pycache__/\n.pytest_cache/\n.venv/\n*.egg-info/\ndist/\n";

const MAIN: &str = r#"def greeting(name: str) -> str:
    return f"Hello, {name}!"


if __name__ == "__main__":
    print(greeting("world"))
"#;

const MAIN_TEST: &str = r#"from main import greeting


def test_greets_by_name():
    assert greeting("Ana") == "Hello, Ana!"
"#;

const FLASK_MAIN: &str = r#"from flask import Flask

app = Flask(__name__)


@app.get("/hello/<name>")
def hello(name: str):
    return {"message": f"Hello, {name}!"}


if __name__ == "__main__":
    app.run(port=8000)
"#;

const FLASK_TEST: &str = r#"from main import app


def test_greets_by_name():
    response = app.test_client().get("/hello/Ana")
    assert response.get_json() == {"message": "Hello, Ana!"}
"#;

const FASTAPI_MAIN: &str = r#"import uvicorn
from fastapi import FastAPI

app = FastAPI()


@app.get("/hello/{name}")
def hello(name: str) -> dict[str, str]:
    return {"message": f"Hello, {name}!"}


if __name__ == "__main__":
    uvicorn.run(app, port=8000)
"#;

const FASTAPI_TEST: &str = r#"from fastapi.testclient import TestClient

from main import app


def test_greets_by_name():
    response = TestClient(app).get("/hello/Ana")
    assert response.json() == {"message": "Hello, Ana!"}
"#;

pub(crate) fn contributions() -> Vec<ScaffoldContribution> {
    [("", ""), (FLASK, "Flask"), (FASTAPI, "FastAPI")].map(|(id, name)| contribution(id, name)).to_vec()
}

fn contribution(id: &str, name: &str) -> ScaffoldContribution {
    ScaffoldContribution {
        build_tool_id: PYTHON_TOOL.to_string(),
        language_id: PYTHON.to_string(),
        template_id: id.to_string(),
        template_name: name.to_string(),
        has_namespace: false,
        runtime_versions: Vec::new(),
        notes: vec![
            LocalizedText::new("pt-BR", "Antes de executar e testar, no terminal do projeto: python3 -m venv .venv e .venv/bin/pip install -r requirements.txt (no Windows, py -m venv .venv e .venv\\Scripts\\pip)."),
            LocalizedText::new("en-US", "Before running and testing it, in the project's terminal: python3 -m venv .venv and .venv/bin/pip install -r requirements.txt (on Windows, py -m venv .venv and .venv\\Scripts\\pip)."),
        ],
        runtime_label: Vec::new(),
    }
}

pub(crate) fn scaffold_files(spec: &ScaffoldSpec) -> Option<Vec<(PathBuf, String)>> {
    if spec.build_tool_id != PYTHON_TOOL || spec.language_id != PYTHON {
        return None;
    }
    let (main, test, requirements) = match spec.template_id.as_str() {
        "" => (MAIN, MAIN_TEST, "pytest\n"),
        FLASK => (FLASK_MAIN, FLASK_TEST, "flask\npytest\n"),
        FASTAPI => (FASTAPI_MAIN, FASTAPI_TEST, "fastapi\nhttpx\npytest\nuvicorn\n"),
        _ => return None,
    };
    let files = [
        ("main.py", main.to_string()),
        ("tests/test_main.py", test.to_string()),
        ("requirements.txt", requirements.to_string()),
        ("pyproject.toml", pyproject(&spec.name)),
        (".gitignore", GITIGNORE.to_string()),
    ];
    Some(files.map(|(path, text)| (PathBuf::from(path), text)).to_vec())
}

/// Tells pytest where `main` is imported from, whatever it is started with.
fn pyproject(name: &str) -> String {
    let name: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') { c } else { '-' }).collect();
    let name = name.trim_matches(['-', '_', '.']);
    let name = if name.is_empty() { "app" } else { name };
    format!("[project]\nname = \"{name}\"\nversion = \"0.1.0\"\nrequires-python = \">=3.10\"\n\n[tool.pytest.ini_options]\npythonpath = [\".\"]\n")
}

#[cfg(test)]
#[path = "scaffold_test.rs"]
mod scaffold_test;
