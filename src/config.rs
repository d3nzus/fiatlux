use anyhow::{Context, bail};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// Environment variable that overrides the FiatLux config directory.
const CONFIG_DIR_ENV: &str = "FIATLUX_CONFIG_DIR";

/// Resolves the FiatLux config directory.
///
/// `FIATLUX_CONFIG_DIR` takes precedence over the OS config directory, which is
/// only queried when the variable is not set.
fn config_root() -> anyhow::Result<PathBuf> {
    let override_dir = std::env::var_os(CONFIG_DIR_ENV);
    let os_config = if override_dir.is_some() {
        None
    } else {
        dirs::config_dir()
    };

    resolve_config_root(override_dir.as_deref(), os_config)
}

/// Resolves the config directory from explicit inputs so it can be tested
/// without mutating the process environment.
fn resolve_config_root(
    override_dir: Option<&OsStr>,
    os_config: Option<PathBuf>,
) -> anyhow::Result<PathBuf> {
    match override_dir {
        Some(dir) if dir.is_empty() => {
            bail!("environment variable `{CONFIG_DIR_ENV}` is set but empty")
        }
        Some(dir) => std::path::absolute(Path::new(dir)).with_context(|| {
            format!(
                "could not resolve `{CONFIG_DIR_ENV}` value `{}`",
                Path::new(dir).display()
            )
        }),
        None => os_config
            .map(|base| base.join("fiatlux"))
            .context("could not determine a config directory for this OS"),
    }
}

// create fiatlux/blueprints folder if not already created, when it exists, return a path to it
pub fn blueprints_dir() -> anyhow::Result<PathBuf> {
    let dir = config_root()?.join("blueprints");
    std::fs::create_dir_all(&dir)
        .with_context(|| format!("could not create blueprints dir `{}`", dir.display()))?;
    Ok(dir)
}

#[cfg(test)]
mod tests {
    use super::{CONFIG_DIR_ENV, resolve_config_root};
    use std::ffi::OsStr;
    use std::path::PathBuf;
    use tempfile::tempdir;

    #[test]
    fn override_takes_precedence_over_os_config() {
        let config = tempdir().expect("failed to create a temp dir");
        let expected = std::path::absolute(config.path()).expect("failed to absolutize temp dir");

        let root = resolve_config_root(
            Some(config.path().as_os_str()),
            Some(PathBuf::from("ignored-os-config")),
        )
        .expect("override should resolve");

        assert_eq!(root, expected);
    }

    #[test]
    fn override_works_without_an_os_config_dir() {
        let config = tempdir().expect("failed to create a temp dir");
        let expected = std::path::absolute(config.path()).expect("failed to absolutize temp dir");

        let root = resolve_config_root(Some(config.path().as_os_str()), None)
            .expect("override should resolve");

        assert_eq!(root, expected);
    }

    #[test]
    fn relative_override_is_absolutized() {
        let root = resolve_config_root(Some(OsStr::new("relative-config")), None)
            .expect("override should resolve");

        assert!(root.is_absolute());
        assert!(root.ends_with("relative-config"));
    }

    #[test]
    fn empty_override_is_rejected() {
        let err = resolve_config_root(Some(OsStr::new("")), Some(PathBuf::from("/tmp/config")))
            .expect_err("empty override should fail");

        let message = err.to_string();
        assert!(message.contains(CONFIG_DIR_ENV), "message was: {message}");
        assert!(message.contains("empty"), "message was: {message}");
    }

    #[test]
    fn os_config_dir_gets_a_fiatlux_suffix() {
        let base = PathBuf::from("user-config");

        let root = resolve_config_root(None, Some(base.clone())).expect("OS config should resolve");

        assert_eq!(root, base.join("fiatlux"));
    }

    #[test]
    fn missing_os_config_dir_is_an_error() {
        let err = resolve_config_root(None, None).expect_err("missing OS config should fail");

        assert!(
            err.to_string().contains("config directory"),
            "message was: {err}"
        );
    }
}
