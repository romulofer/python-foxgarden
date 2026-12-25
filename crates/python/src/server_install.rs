//! Installing `jedi-language-server` into a virtual environment of FoxGarden's
//! own, apart from every project's.
//!
//! `servers/jedi/requirements.txt` pins each package by version and hash, and
//! pip refuses one that differs. Only wheels are taken: nothing of theirs runs
//! while it is installed. To raise a version, make the file again with the
//! command in its first lines, given the new `jedi-language-server==<version>`.

use std::path::{Path, PathBuf};
use std::process::Command;

use fg_extension::{CommandSpec, InstallFile, InstallMethod, LatestVersionSource, ServerInstall};

use crate::server::JEDI_BINARY;

const REQUIREMENTS: &str = "requirements.txt";
/// The virtual environment's folder in the install's.
const ENVIRONMENT: &str = "environment";
/// The oldest Python the server runs on.
const MINIMUM: (u32, u32) = (3, 10);

/// Where a virtual environment keeps its programs, and what they end with.
const PROGRAMS: (&str, &str) = if cfg!(windows) { ("Scripts", ".exe") } else { ("bin", "") };

pub(crate) fn install() -> ServerInstall {
    let (folder, suffix) = PROGRAMS;
    ServerInstall {
        version: "0.47.0".to_string(),
        method: InstallMethod::Packages {
            name: JEDI_BINARY.to_string(),
            files: vec![InstallFile {
                name: REQUIREMENTS.to_string(),
                contents: include_str!("servers/jedi/requirements.txt").to_string(),
            }],
        },
        launcher: vec![ENVIRONMENT.to_string(), folder.to_string(), format!("{JEDI_BINARY}{suffix}")],
        github_repo: "pappasam/jedi-language-server".to_string(),
        latest_version_source: LatestVersionSource::PyPi(JEDI_BINARY.to_string()),
        note: "Installs the server with pip into an environment of its own, each package checked against a pinned \
               checksum. Needs Python 3.10 or newer; the project may be on an older one. The one in the project's \
               environment goes before it."
            .to_string(),
    }
}

/// The commands that make the environment in `folder` and fill it.
pub(crate) fn commands(folder: &Path) -> Result<Vec<CommandSpec>, String> {
    let python = usable_python()?;
    let environment = folder.join(ENVIRONMENT);
    let (programs, suffix) = PROGRAMS;
    let its_python = environment.join(programs).join(format!("python{suffix}"));
    let install = ["-m", "pip", "install", "--disable-pip-version-check", "--no-input", "--require-hashes", "--only-binary", ":all:", "-r"];
    Ok(vec![
        CommandSpec::new(python, folder).args(["-m", "venv", "--clear", ENVIRONMENT]),
        CommandSpec::new(its_python, folder).args(install).arg(REQUIREMENTS),
    ])
}

/// A Python on `PATH` that the server runs on and that makes environments. The
/// newest is not looked for: the plain name first, then those named by version.
pub(crate) fn usable_python() -> Result<PathBuf, String> {
    let plain = ["python3", "python"].map(str::to_string);
    let versioned = (MINIMUM.1..=MINIMUM.1 + 8).rev().map(|minor| format!("python3.{minor}"));
    let mut without_venv = false;
    for name in plain.into_iter().chain(versioned) {
        match what_it_is(&name) {
            Some((version, true)) if version >= MINIMUM => return Ok(name.into()),
            Some((version, false)) if version >= MINIMUM => without_venv = true,
            _ => {}
        }
    }
    let (major, minor) = MINIMUM;
    Err(if without_venv {
        "Python's `venv` module is missing; on Debian and Ubuntu it is the package python3-venv".to_string()
    } else {
        format!("{JEDI_BINARY} needs Python {major}.{minor} or newer, and none was found on PATH")
    })
}

/// The version of the Python called `name`, and whether it makes environments
/// with pip in them.
fn what_it_is(name: &str) -> Option<((u32, u32), bool)> {
    const ASK: &str = "import sys, importlib.util as u; print(*sys.version_info[:2], int(all(map(u.find_spec, ('venv', 'ensurepip')))))";
    let output = Command::new(name).args(["-c", ASK]).output().ok()?;
    parse(&String::from_utf8_lossy(&output.stdout))
}

fn parse(answer: &str) -> Option<((u32, u32), bool)> {
    let mut words = answer.split_whitespace().map(str::parse::<u32>);
    Some(((words.next()?.ok()?, words.next()?.ok()?), words.next()?.ok()? == 1))
}

#[cfg(test)]
#[path = "server_install_test.rs"]
mod server_install_test;
