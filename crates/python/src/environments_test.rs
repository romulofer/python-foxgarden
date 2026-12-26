use super::*;

/// An environment in `home`, as `venv` and `virtualenv` leave it.
fn environment(home: &Path, config: &str) -> PathBuf {
    let python = home.join(INTERPRETERS[0]);
    std::fs::create_dir_all(python.parent().unwrap()).unwrap();
    std::fs::write(&python, "").unwrap();
    std::fs::write(home.join("pyvenv.cfg"), config).unwrap();
    python
}

fn choose(project_root: &Path, value: &str) {
    let file = project_root.join(PROJECT_CONFIG_FILE);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, serde_json::json!({ PROJECT_SETTINGS_KEY: { ENVIRONMENT_SETTING: value } }).to_string()).unwrap();
}

/// Each option as `label value`, those below `root` told by their place in it.
fn shown(options: &[ProjectSettingOption], root: &Path) -> Vec<String> {
    options
        .iter()
        .map(|option| {
            let path = Path::new(&option.value);
            let value = path.strip_prefix(root).unwrap_or(path).to_string_lossy().replace('\\', "/");
            format!("{} {value}", option.label("en-US"))
        })
        .collect()
}

#[test]
fn a_project_without_an_environment_uses_the_interpreter_on_the_path() {
    let dir = tempfile::tempdir().unwrap();
    let expected = if cfg!(windows) { "python" } else { "python3" };
    assert_eq!(interpreter(dir.path()), PathBuf::from(expected));
}

#[test]
fn an_environment_in_the_project_wins_the_hidden_one_first() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["env", "venv", ".venv"] {
        let python = environment(&dir.path().join(name), "");
        assert_eq!(interpreter(dir.path()), python);
    }
}

#[test]
fn the_chosen_environment_wins_over_the_one_in_the_project() {
    let dir = tempfile::tempdir().unwrap();
    environment(&dir.path().join(".venv"), "");
    let inside = environment(&dir.path().join("model_venv"), "");
    let elsewhere = tempfile::tempdir().unwrap();
    let outside = environment(elsewhere.path(), "");

    choose(dir.path(), "model_venv");
    assert_eq!(interpreter(dir.path()), inside);
    choose(dir.path(), &elsewhere.path().display().to_string());
    assert_eq!(interpreter(dir.path()), outside);
    choose(dir.path(), &outside.display().to_string());
    assert_eq!(interpreter(dir.path()), outside, "the interpreter itself");
}

#[test]
fn a_chosen_path_that_is_not_on_this_machine_is_as_good_as_none() {
    let dir = tempfile::tempdir().unwrap();
    let own = environment(&dir.path().join(".venv"), "");
    for value in ["/somewhere/else/venv", "  "] {
        choose(dir.path(), value);
        assert_eq!(interpreter(dir.path()), own, "{value:?}");
    }
}

/// Running on another interpreter without a word would hide the mistake.
#[test]
fn a_chosen_folder_without_an_interpreter_is_not_passed_over() {
    let dir = tempfile::tempdir().unwrap();
    environment(&dir.path().join(".venv"), "");
    std::fs::create_dir(dir.path().join("src")).unwrap();
    choose(dir.path(), "src");
    assert_eq!(interpreter(dir.path()), dir.path().join("src").join(INTERPRETERS[0]));
}

#[test]
fn a_program_is_looked_for_beside_the_chosen_interpreter() {
    let dir = tempfile::tempdir().unwrap();
    environment(&dir.path().join(".venv"), "");
    let python = environment(&dir.path().join("tools"), "");
    choose(dir.path(), "tools");
    assert_eq!(environment_program(dir.path(), "pylsp"), None);

    let program = python.with_file_name(format!("pylsp{EXE_SUFFIX}"));
    std::fs::write(&program, "").unwrap();
    assert_eq!(environment_program(dir.path(), "pylsp"), Some(program));
}

#[test]
fn environments_of_the_project_are_offered_by_their_name_with_their_version() {
    let dir = tempfile::tempdir().unwrap();
    environment(&dir.path().join(".venv"), "home = /usr/bin\nversion = 3.12.3\n");
    environment(&dir.path().join("model_venv"), "implementation = CPython\nversion_info = 3.11.6.final.0\n");
    environment(&dir.path().join("unversioned"), "home = /usr/bin\n");
    // A folder with a script of that name in it is no environment.
    let script = dir.path().join("tools").join(INTERPRETERS[0]);
    std::fs::create_dir_all(script.parent().unwrap()).unwrap();
    std::fs::write(script, "").unwrap();
    // An environment whose interpreter was removed.
    std::fs::create_dir(dir.path().join("broken")).unwrap();
    std::fs::write(dir.path().join("broken/pyvenv.cfg"), "version = 3.8.1").unwrap();

    assert_eq!(
        shown(&found_in(dir.path(), &[], &[]), dir.path()),
        ["Python 3.12.3 .venv", "Python 3.11.6 model_venv", "Python unversioned"]
    );
}

#[test]
fn those_kept_elsewhere_follow_the_ones_made_for_the_project_first() {
    let dir = tempfile::tempdir().unwrap();
    let kept = tempfile::tempdir().unwrap();
    environment(&kept.path().join("envs/another"), "version = 3.10.1");
    environment(&kept.path().join("envs/shop-x1"), "version = 3.12.3");
    std::fs::write(kept.path().join("envs/shop-x1/.project"), format!("{}\n", dir.path().display())).unwrap();
    // An install rather than an environment: its library's folder has the version
    // (on Windows it is just `Lib`).
    let install = kept.path().join("versions/mine");
    environment(&install, "");
    std::fs::remove_file(install.join("pyvenv.cfg")).unwrap();
    std::fs::create_dir_all(install.join("lib/python3.13")).unwrap();

    let shared = [kept.path().join("missing"), kept.path().join("envs"), kept.path().join("versions")];
    assert_eq!(
        shown(&found_in(dir.path(), &shared, &[]), kept.path()),
        ["Python 3.12.3 envs/shop-x1", "Python 3.10.1 envs/another", if cfg!(windows) { "Python versions/mine" } else { "Python 3.13 versions/mine" }]
    );
}

#[cfg(unix)]
#[test]
fn interpreters_on_the_path_are_offered_once_each() {
    let dir = tempfile::tempdir().unwrap();
    let root = tempfile::tempdir().unwrap();
    let (bin, shims) = (root.path().join("bin"), root.path().join("shims"));
    for folder in [&bin, &shims] {
        std::fs::create_dir(folder).unwrap();
        for name in ["python3.12", "python3.12-config", "python3-config", "python3.x", "pythonw"] {
            std::fs::write(folder.join(name), "").unwrap();
        }
    }
    std::os::unix::fs::symlink("python3.12", bin.join("python3")).unwrap();
    std::os::unix::fs::symlink(&bin, root.path().join("same")).unwrap();

    let on_path = [shims, bin, root.path().join("same")];
    assert_eq!(shown(&found_in(dir.path(), &[], &on_path), root.path()), ["Python 3.12 bin/python3"]);
}

#[test]
#[ignore = "lists what this machine has"]
fn what_this_machine_has() {
    let root = std::env::var_os("FOXGARDEN_PYTHON_PROJECT").map(PathBuf::from).unwrap_or_default();
    let start = std::time::Instant::now();
    let options = found(&root);
    println!("{:?}", start.elapsed());
    for line in shown(&options, &root) {
        println!("{line}");
    }
}

/// Python's own library, at least, wherever this runs.
#[cfg(unix)]
#[test]
fn the_libraries_are_where_the_interpreter_looks() {
    let project = tempfile::tempdir().unwrap();
    // A module of the project's that has the name of one that is asked.
    std::fs::write(project.path().join("os.py"), "raise SystemExit(1)\n").unwrap();
    let folders = library_folders(project.path());
    if !std::process::Command::new("python3").arg("--version").output().is_ok_and(|output| output.status.success()) {
        assert!(folders.is_empty());
        return;
    }
    assert!(folders.iter().any(|folder| folder.join("json/__init__.py").is_file()), "{folders:?}");
    assert!(folders.iter().all(|folder| !folder.starts_with(project.path())));
}
