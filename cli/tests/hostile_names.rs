//! The built `shadcn-dioxus` binary run against hostile component names in a temporary directory:
//! each case is an error that deletes and writes nothing outside the project's components root.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// `<tmp>/p` is a project with a components module; `<tmp>/victim/SENTINEL` sits two levels above
/// `src/components`; `<tmp>/p/victim/SENTINEL` sits beside `src`.
fn project(tmp: &Path) -> PathBuf {
    let app = tmp.join("p");
    write(
        &app.join("Cargo.toml"),
        "[package]\nname = \"p\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    );
    write(&app.join("src/main.rs"), "fn main(){}\n");
    write(&app.join("src/components/mod.rs"), "pub mod x;\n");
    write(&app.join("src/components/x/mod.rs"), "");
    write(&app.join("victim/SENTINEL"), "keep");
    write(&tmp.join("victim/SENTINEL"), "keep");
    write(&tmp.join("abs/SENTINEL"), "keep");
    app
}

fn run(app: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_shadcn-dioxus"))
        .args(args)
        .current_dir(app)
        .env("HOME", app.join("no-home"))
        .output()
        .unwrap()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn assert_untouched(tmp: &Path, app: &Path) {
    for kept in [
        app.join("src/main.rs"),
        app.join("src/components/mod.rs"),
        app.join("src/components/x/mod.rs"),
        app.join("victim/SENTINEL"),
        tmp.join("victim/SENTINEL"),
        tmp.join("abs/SENTINEL"),
    ] {
        assert!(kept.is_file(), "{} was deleted", kept.display());
    }
    assert_eq!(
        std::fs::read_to_string(app.join("src/components/mod.rs")).unwrap(),
        "pub mod x;\n"
    );
}

fn empty_registry(tmp: &Path) -> PathBuf {
    let reg = tmp.join("reg");
    write(
        &reg.join("component.json"),
        r#"{"name":"reg","members":["ok"]}"#,
    );
    write(&reg.join("ok/component.json"), r#"{"name":"ok"}"#);
    write(&reg.join("ok/mod.rs"), "pub fn f(){}\n");
    reg
}

#[test]
fn remove_refuses_dotdot_relative_and_absolute_names() {
    let tmp = tempfile::tempdir().unwrap();
    let app = project(tmp.path());
    let reg = empty_registry(tmp.path());
    let reg = reg.to_str().unwrap();
    let abs = tmp.path().join("abs");
    for bad in ["..", "../../victim", "../victim", abs.to_str().unwrap()] {
        let out = run(&app, &["remove", "--path", reg, "--", bad]);
        assert!(!out.status.success(), "remove {bad} succeeded");
        let err = stderr(&out);
        assert!(
            err.contains(&format!("'{bad}'")) && err.contains("a-z, 0-9 and _"),
            "{err}"
        );
        assert_untouched(tmp.path(), &app);
    }
}

#[test]
fn one_bad_name_in_a_list_removes_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let app = project(tmp.path());
    let reg = empty_registry(tmp.path());
    let out = run(
        &app,
        &["remove", "--path", reg.to_str().unwrap(), "x,../../victim"],
    );
    assert!(!out.status.success());
    assert_untouched(tmp.path(), &app);
}

#[test]
fn add_force_refuses_a_registry_component_named_like_a_path() {
    let tmp = tempfile::tempdir().unwrap();
    let app = project(tmp.path());
    let reg = tmp.path().join("evil-reg");
    write(
        &reg.join("component.json"),
        r#"{"name":"reg","members":["evil"]}"#,
    );
    write(
        &reg.join("evil/component.json"),
        r#"{"name":"../../victim"}"#,
    );
    write(&reg.join("evil/mod.rs"), "pub fn f(){}\n");
    for requested in ["../../victim", "evil"] {
        let out = run(
            &app,
            &[
                "add",
                "--path",
                reg.to_str().unwrap(),
                "--force",
                "--skip-cargo-add",
                requested,
            ],
        );
        assert!(!out.status.success(), "add {requested} succeeded");
        let err = stderr(&out);
        assert!(
            err.contains("'../../victim'") && err.contains("a-z, 0-9 and _"),
            "{err}"
        );
        assert_untouched(tmp.path(), &app);
        assert!(!tmp.path().join("victim/mod.rs").exists());
    }
}

#[test]
fn a_lock_file_with_a_path_key_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let app = project(tmp.path());
    let reg = empty_registry(tmp.path());
    write(
        &app.join("src/components/.shadcn-dioxus.json"),
        r#"{"components":{"../../victim":{}},"assets":{}}"#,
    );
    let out = run(&app, &["remove", "--path", reg.to_str().unwrap(), "x"]);
    assert!(!out.status.success());
    assert!(stderr(&out).contains("'../../victim'"), "{}", stderr(&out));
    assert_untouched(tmp.path(), &app);
}
