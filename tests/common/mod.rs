//! Shared helpers for the CLI integration tests.

#![allow(dead_code)]

use assert_cmd::Command;
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

/// An isolated FiatLux environment with a private config dir and working dir.
pub struct TestEnv {
    _temp: TempDir,
    config: PathBuf,
    work: PathBuf,
    xdg: PathBuf,
}

impl Default for TestEnv {
    fn default() -> Self {
        Self::new()
    }
}

impl TestEnv {
    pub fn new() -> Self {
        let temp = TempDir::new().expect("failed to create a temp dir");
        let config = temp.path().join("cfg");
        let xdg = temp.path().join("xdg");
        let work = temp.path().join("work");
        fs::create_dir_all(&work).expect("failed to create the work dir");

        Self {
            _temp: temp,
            config,
            work,
            xdg,
        }
    }

    /// Directory backing `FIATLUX_CONFIG_DIR`.
    pub fn config(&self) -> &Path {
        &self.config
    }

    /// Working directory the CLI runs in.
    pub fn work(&self) -> &Path {
        &self.work
    }

    /// OS config dir the CLI would use if the override were ignored.
    pub fn xdg_config(&self) -> &Path {
        &self.xdg
    }

    /// A `fiatlux` command pointed at this isolated environment.
    pub fn cmd(&self) -> Command {
        let mut cmd = Command::cargo_bin("fiatlux").expect("failed to locate the fiatlux binary");
        cmd.env("FIATLUX_CONFIG_DIR", &self.config)
            .env("XDG_CONFIG_HOME", &self.xdg)
            .current_dir(&self.work);
        cmd
    }

    /// Writes `yaml` as `<config>/blueprints/<name>.yaml`.
    pub fn write_blueprint(&self, name: &str, yaml: &str) {
        let dir = self.config.join("blueprints");
        fs::create_dir_all(&dir).expect("failed to create the blueprints dir");
        fs::write(dir.join(format!("{name}.yaml")), yaml).expect("failed to write the blueprint");
    }
}
