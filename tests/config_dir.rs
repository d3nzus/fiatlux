mod common;

use common::TestEnv;
use std::fs;

#[test]
fn list_reads_blueprints_from_the_config_override() {
    let env = TestEnv::new();
    env.write_blueprint("hello", "directories:\n  - main.js\n");

    let output = env
        .cmd()
        .arg("list")
        .output()
        .expect("failed to run fiatlux");
    let stdout = String::from_utf8_lossy(&output.stdout);

    assert!(output.status.success(), "list failed: {output:?}");
    assert!(stdout.contains("hello"), "stdout was: {stdout}");
    assert!(
        !env.xdg_config().join("fiatlux").exists(),
        "the OS config dir was touched even though the override was set"
    );
}

#[test]
fn import_writes_into_the_config_override() {
    let env = TestEnv::new();
    let source = env.work().join("hello.yaml");
    fs::write(&source, "directories:\n  - main.js\n")
        .expect("failed to write the source blueprint");

    env.cmd()
        .arg("import")
        .arg("hello")
        .arg(&source)
        .assert()
        .success();

    let imported = env.config().join("blueprints").join("hello.yaml");
    assert!(
        imported.is_file(),
        "imported blueprint missing at {imported:?}"
    );
}

#[test]
fn init_reads_a_blueprint_from_the_config_override() {
    let env = TestEnv::new();
    env.write_blueprint(
        "hello",
        "directories:\n  - main.js\n  - src:\n      - app.js\n",
    );

    env.cmd()
        .arg("init")
        .arg("hello")
        .arg("demo")
        .assert()
        .success();

    assert!(env.work().join("demo").join("main.js").is_file());
    assert!(env.work().join("demo").join("src").join("app.js").is_file());
}

#[test]
fn empty_config_override_is_rejected() {
    let env = TestEnv::new();

    let output = env
        .cmd()
        .env("FIATLUX_CONFIG_DIR", "")
        .arg("list")
        .output()
        .expect("failed to run fiatlux");
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(!output.status.success(), "list unexpectedly succeeded");
    assert!(
        stderr.contains("FIATLUX_CONFIG_DIR"),
        "stderr was: {stderr}"
    );
}
