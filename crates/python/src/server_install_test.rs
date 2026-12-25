use super::*;

/// pip fetches nothing that the file does not pin by version and hash.
#[test]
fn every_package_is_pinned_by_its_hash() {
    let InstallMethod::Packages { files, .. } = install().method else { panic!("the server is a package") };
    let [requirements] = &files[..] else { panic!("one file") };
    assert_eq!(requirements.name, REQUIREMENTS);

    let lines = requirements.contents.replace("\\\n", " ");
    let packages: Vec<&str> = lines.lines().filter(|line| !line.trim_start().starts_with('#') && !line.trim().is_empty()).collect();
    assert!(packages.len() > 5, "{packages:?}");
    for package in &packages {
        assert!(package.contains("==") && package.contains("--hash=sha256:"), "{package}");
    }
    assert!(packages.iter().any(|package| package.starts_with(&format!("{JEDI_BINARY}=={} ", install().version))));
}

#[test]
fn what_a_python_says_of_itself_is_read() {
    assert_eq!(parse("3 11 1\n"), Some(((3, 11), true)));
    assert_eq!(parse("3 12 0\n"), Some(((3, 12), false)));
    assert_eq!(parse(""), None);
}

/// The packages go into an environment in the folder, through its own pip.
#[test]
fn the_server_goes_into_an_environment_of_its_own() {
    if usable_python().is_err() {
        return;
    }
    let folder = Path::new("/cache/jedi");
    let commands = commands(folder).unwrap();
    let [make, fill] = &commands[..] else { panic!("two commands") };
    assert_eq!(make.args, ["-m", "venv", "--clear", ENVIRONMENT]);
    assert!(fill.program.starts_with(folder.join(ENVIRONMENT)));
    assert!(fill.args.iter().any(|arg| arg == "--require-hashes"));
    let launcher: PathBuf = install().launcher.iter().collect();
    assert_eq!(fill.program.parent(), folder.join(launcher).parent(), "the server is beside that Python");
}
