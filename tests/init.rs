mod common;

use common::TestEnv;
use predicates::str::contains;
use std::fs;

#[test]
fn init_rejects_a_parent_directory_project_name() {
    let env = TestEnv::new();

    env.cmd()
        .args(["init", "hello", ".."])
        .assert()
        .failure()
        .stderr(contains("project name"));
}

#[test]
fn init_rejects_a_separator_in_the_project_name() {
    let env = TestEnv::new();

    env.cmd()
        .args(["init", "hello", "nested/demo"])
        .assert()
        .failure()
        .stderr(contains("single path component"));
}

#[test]
fn init_rejects_a_windows_reserved_project_name() {
    let env = TestEnv::new();

    env.cmd()
        .args(["init", "hello", "CON"])
        .assert()
        .failure()
        .stderr(contains("reserved device name"));

    assert!(
        !env.work().join("CON").exists(),
        "a reserved project name must not create a directory"
    );
}

#[test]
fn init_rejects_a_traversing_blueprint_name() {
    let env = TestEnv::new();

    env.cmd()
        .args(["init", "../escape", "demo"])
        .assert()
        .failure()
        .stderr(contains("blueprint name"));

    assert!(
        !env.work().join("demo").exists(),
        "an invalid blueprint name must not scaffold anything"
    );
}

#[test]
fn init_rejects_an_absolute_blueprint_path() {
    let env = TestEnv::new();
    let source = env.work().join("elsewhere.yaml");

    env.cmd()
        .arg("init")
        .arg(&source)
        .arg("demo")
        .assert()
        .failure()
        .stderr(contains("blueprint name"));

    assert!(
        !env.work().join("demo").exists(),
        "an absolute blueprint path must not scaffold anything"
    );
}

#[test]
fn init_rejects_a_reserved_blueprint_name() {
    let env = TestEnv::new();

    env.cmd()
        .args(["init", "NUL", "demo"])
        .assert()
        .failure()
        .stderr(contains("reserved device name"));
}

#[test]
fn import_rejects_a_traversing_blueprint_name() {
    let env = TestEnv::new();
    let source = env.work().join("hello.yaml");
    fs::write(&source, "directories:\n  - main.js\n")
        .expect("failed to write the source blueprint");

    env.cmd()
        .args(["import", "../escape"])
        .arg(&source)
        .assert()
        .failure()
        .stderr(contains("blueprint name"));

    let temp_root = env
        .config()
        .parent()
        .expect("config dir should have a parent");
    assert!(
        !temp_root.join("escape.yaml").exists(),
        "the import escaped the config directory"
    );
    assert!(
        !env.config().join("blueprints").exists(),
        "an invalid blueprint name must not create the blueprints directory"
    );
}
