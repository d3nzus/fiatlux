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

#[test]
fn init_rejects_a_traversing_file_entry() {
    let env = TestEnv::new();
    env.write_blueprint("evil", "directories:\n  - ../escape\n");

    env.cmd()
        .args(["init", "evil", "demo"])
        .assert()
        .failure()
        .stderr(contains("blueprint file name"));

    assert!(
        !env.work().join("demo").exists(),
        "an invalid file entry must not scaffold anything"
    );
    assert!(
        !env.work().join("escape").exists(),
        "a file entry escaped the project root"
    );
}

#[test]
fn init_rejects_a_traversing_directory_entry() {
    let env = TestEnv::new();
    env.write_blueprint("evil", "directories:\n  - ../escape: []\n");

    env.cmd()
        .args(["init", "evil", "demo"])
        .assert()
        .failure()
        .stderr(contains("blueprint directory name"));

    assert!(!env.work().join("demo").exists());
    assert!(!env.work().join("escape").exists());
}

#[test]
fn init_rejects_duplicate_paths() {
    let env = TestEnv::new();
    env.write_blueprint("dupes", "directories:\n  - README\n  - README\n");

    env.cmd()
        .args(["init", "dupes", "demo"])
        .assert()
        .failure()
        .stderr(contains("twice as a file"));
}

#[test]
fn init_rejects_file_and_directory_conflicts() {
    let env = TestEnv::new();
    env.write_blueprint("conflict", "directories:\n  - src.txt\n  - src.txt: []\n");

    env.cmd()
        .args(["init", "conflict", "demo"])
        .assert()
        .failure()
        .stderr(contains("both a file and a directory"));
}

#[test]
fn init_rejects_duplicate_yaml_keys_in_nested_entries() {
    let env = TestEnv::new();
    env.write_blueprint(
        "dupes",
        "directories:\n  - src:\n      nested: [a.js]\n      nested: [b.js]\n",
    );

    env.cmd()
        .args(["init", "dupes", "demo"])
        .assert()
        .failure()
        .stderr(contains("duplicate"));

    assert!(!env.work().join("demo").exists());
}

#[test]
fn dry_run_rejects_an_invalid_blueprint_without_creating_anything() {
    let env = TestEnv::new();
    env.write_blueprint("evil", "directories:\n  - ../escape\n");

    env.cmd()
        .args(["init", "evil", "demo", "--dry-run"])
        .assert()
        .failure()
        .stderr(contains("blueprint file name"));

    assert!(!env.work().join("demo").exists());
}

#[test]
fn dry_run_reports_the_plan_without_creating_anything() {
    let env = TestEnv::new();
    env.write_blueprint("hello", "directories:\n  - src:\n      - main.js\n");

    env.cmd()
        .args(["init", "hello", "demo", "--dry-run"])
        .assert()
        .success()
        .stdout(contains("1 directories, 1 files, 0 scripts"));

    assert!(!env.work().join("demo").exists());
}

#[test]
fn init_preserves_dotfiles_dotted_names_and_adds_txt() {
    let env = TestEnv::new();
    env.write_blueprint(
        "mixed",
        "directories:\n  - src:\n      - main.js\n  - TODO\n  - .gitignore\n  - v1.2\n",
    );

    env.cmd().args(["init", "mixed", "demo"]).assert().success();

    let demo = env.work().join("demo");
    assert!(demo.join("src").join("main.js").is_file());
    assert!(demo.join("TODO.txt").is_file());
    assert!(demo.join(".gitignore").is_file());
    assert!(demo.join("v1.2").is_file());
}

#[test]
fn init_rejects_an_unknown_top_level_field() {
    let env = TestEnv::new();
    env.write_blueprint("typo", "directorie:\n  - main.js\n");

    env.cmd()
        .args(["init", "typo", "demo"])
        .assert()
        .failure()
        .stderr(contains("unknown field"));

    assert!(
        !env.work().join("demo").exists(),
        "a typo must not create an empty project"
    );
}

#[test]
fn init_rejects_a_blueprint_with_no_directories_or_scripts() {
    let env = TestEnv::new();
    env.write_blueprint("empty", "directories: []\nscripts: []\n");

    env.cmd()
        .args(["init", "empty", "demo"])
        .assert()
        .failure()
        .stderr(contains("no directories or scripts"));

    assert!(!env.work().join("demo").exists());
}

#[test]
fn init_accepts_scripts_only_blueprints_with_metadata() {
    let env = TestEnv::new();
    env.write_blueprint(
        "meta",
        "description: demo\nauthor: me\nversion: \"1.0\"\n\
         directories: []\nscripts:\n  - echo ok\n",
    );

    env.cmd().args(["init", "meta", "demo"]).assert().success();

    assert!(env.work().join("demo").is_dir());
}

#[test]
fn init_refuses_an_existing_directory_without_force() {
    let env = TestEnv::new();
    env.write_blueprint("hello", "directories:\n  - main.js\n");

    let demo = env.work().join("demo");
    fs::create_dir(&demo).expect("failed to create the existing project dir");
    fs::write(demo.join("keep.txt"), "original").expect("failed to seed a pre-existing file");

    env.cmd()
        .args(["init", "hello", "demo"])
        .assert()
        .failure()
        .stderr(contains("already exists"));

    assert_eq!(
        fs::read_to_string(demo.join("keep.txt")).expect("pre-existing file was deleted"),
        "original"
    );
    assert!(!demo.join("main.js").exists());
}

#[test]
fn force_scaffolds_into_an_existing_directory_without_overwriting_files() {
    let env = TestEnv::new();
    env.write_blueprint(
        "hello",
        "directories:\n  - main.js\n  - src:\n      - app.js\n",
    );

    let demo = env.work().join("demo");
    fs::create_dir(&demo).expect("failed to create the existing project dir");
    fs::write(demo.join("keep.txt"), "original").expect("failed to seed a pre-existing file");
    fs::write(demo.join("main.js"), "mine").expect("failed to seed a pre-existing file");

    env.cmd()
        .args(["init", "hello", "demo", "--force"])
        .assert()
        .success()
        .stderr(contains("Skipping existing file"));

    assert_eq!(
        fs::read_to_string(demo.join("keep.txt")).expect("pre-existing file was deleted"),
        "original"
    );
    assert_eq!(
        fs::read_to_string(demo.join("main.js")).expect("existing file was deleted"),
        "mine",
        "an existing file was truncated"
    );
    assert!(demo.join("src").join("app.js").is_file());
}

#[test]
fn failed_script_removes_a_new_project() {
    let env = TestEnv::new();
    env.write_blueprint("fail", "directories:\n  - main.js\nscripts:\n  - exit 1\n");

    env.cmd()
        .args(["init", "fail", "demo"])
        .assert()
        .failure()
        .stderr(contains("Removed partial project"));

    assert!(
        !env.work().join("demo").exists(),
        "a failed script must not leave a partial project"
    );
}

#[test]
fn keep_on_error_preserves_the_partial_project() {
    let env = TestEnv::new();
    env.write_blueprint("fail", "directories:\n  - main.js\nscripts:\n  - exit 1\n");

    env.cmd()
        .args(["init", "fail", "demo", "--keep-on-error"])
        .assert()
        .failure()
        .stderr(contains("Kept partial project"));

    assert!(
        env.work().join("demo").join("main.js").is_file(),
        "--keep-on-error should keep the generated files"
    );
}

#[test]
fn force_failure_rolls_back_only_what_this_run_created() {
    let env = TestEnv::new();
    env.write_blueprint("fail", "directories:\n  - main.js\nscripts:\n  - exit 1\n");

    let demo = env.work().join("demo");
    fs::create_dir(&demo).expect("failed to create the existing project dir");
    fs::write(demo.join("keep.txt"), "original").expect("failed to seed a pre-existing file");

    env.cmd()
        .args(["init", "fail", "demo", "--force"])
        .assert()
        .failure()
        .stderr(contains("left pre-existing directory"));

    assert_eq!(
        fs::read_to_string(demo.join("keep.txt")).expect("pre-existing file was deleted"),
        "original"
    );
    assert!(
        !demo.join("main.js").exists(),
        "the scaffolded file should have been rolled back"
    );
}

#[test]
fn init_rejects_a_destination_that_is_not_a_directory() {
    let env = TestEnv::new();
    env.write_blueprint("hello", "directories:\n  - main.js\n");

    let demo = env.work().join("demo");
    fs::write(&demo, "not a directory").expect("failed to seed a file destination");

    env.cmd()
        .args(["init", "hello", "demo", "--force"])
        .assert()
        .failure()
        .stderr(contains("is not a directory"));

    assert_eq!(
        fs::read_to_string(&demo).expect("the destination file was modified"),
        "not a directory"
    );
}
