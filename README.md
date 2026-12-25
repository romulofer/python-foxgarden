# python-foxgarden

Python support for [FoxGarden](../foxgarden), as an extension rather than as
part of the editor.

It reaches the editor only through `fg-extension`, like
[`spring-foxgarden`](../spring-foxgarden) and [`kmp-foxgarden`](../kmp-foxgarden).
This checkout must sit beside `foxgarden`, which compiles it in.

## What it contributes today

| Contribution | Detail |
|---|---|
| Language | `python` (`.py`, `.pyi`, `.pyw`) and its file icon |
| Grammar | `tree-sitter-python` with its own highlight query (`queries/highlights_python.scm`, forked unchanged), and the node kinds for sticky scroll, folding and import blocks |
| Build tool | `python`, found by `pyproject.toml`, `requirements.txt`, `setup.py`, `setup.cfg`, `Pipfile` or `main.py`. There is nothing to compile, so a run launches at once, with the project's interpreter (below) or `python3` (`python` on Windows), unbuffered so the run panel sees output as it happens |
| Run marker | A ▶ on a module-level `if __name__ == "__main__":`, and on each pytest test (`test_*` functions, `Test*` or `unittest.TestCase` classes and their methods) in a `test_*.py` / `*_test.py` file, run as `python -m pytest <node id>`. Both run in a folder with none of the files above too, and so does any `.py` through Run ▸ Run File, guard or not; Run Project takes `main.py` without it open |
| Tests | A pass/fail summary with a jump to each failure and a rerun of the failed ones, read from pytest's JUnit report; Test runs all that pytest collects |
| Debugger | [`debugpy`](https://github.com/microsoft/debugpy), for a file and for tests: breakpoints with conditions, hit counts and log messages, pausing on exceptions (all, or only the classes you name), stepping, variables (on hover too), expressions |
| Formatter | Ruff or Black, for Format Document (`Ctrl+Shift+I`) and Format on Save: the one the nearest `pyproject.toml` or `ruff.toml` configures, from the project's environment or the `PATH`; with neither configured, the one the environment holds |
| Linter | Ruff, with Settings ▸ *Show Problems of the Project's Linter* on: its problems and fixes (`Alt+Enter`), where the project configures it or has it in its environment |
| Language server | [`jedi-language-server`](https://github.com/pappasam/jedi-language-server) (Jedi behind LSP): completion, hover, go to definition, references, rename, symbols |

The project's interpreter is the one of the virtual environment in its folder
(`.venv`, `venv`, `env`). Settings ▸ Project Settings… picks another: an
environment of any name in the project, one that Poetry, Pipenv,
virtualenvwrapper, Conda, pyenv or uv keeps elsewhere, an interpreter on the
`PATH`, or any path typed. Runs, tests, the debugger and the language server all
follow it.

The language server is not bundled; install it in Settings ▸ Language Servers…
(into an environment of its own, with every package pinned by hash; needs Python
3.10 or newer) or with `pip install jedi-language-server`. FoxGarden takes the
one in the project's environment, else the installed one, else one on `PATH`; a
path set in that dialog wins over all. A project that has an
environment hands its interpreter to Jedi (`workspace.environmentPath`), so
imports resolve against the packages the project installed.

The debugger is not bundled either: the interpreter that runs the program has to
import it, so install it in the project's environment with `pip install debugpy`.
The processes a program starts are not debugged, which leaves out a server's code
under a reloader (`flask run --debug`, `uvicorn --reload`, Django's `runserver`
without `--noreload`).

## Not here yet

Debugging of subprocesses, a
project scaffold and an installer for the language server.

## Development

```sh
cargo test --workspace
```

The language server is exercised end to end by `#[ignore]`d tests in
`foxgarden` (`FOXGARDEN_JEDI_LANGUAGE_SERVER=<path> cargo test -p foxgarden --bin
foxgarden -- --ignored jedi`).
