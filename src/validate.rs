//! Validation for user-supplied directory or file names.
//!
//! The rules are intentionally stricter than any single platform: a blueprint
//! that passes validation here is portable across Windows, macOS, and Linux.

use anyhow::{Result, bail};
use std::path::{Component, Path};

/// Windows device names that are reserved even when they carry an extension.
const RESERVED_NAMES: [&str; 23] = [
    "AUX", "CLOCK$", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9", "CON",
    "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9", "NUL", "PRN",
];

/// Characters Windows rejects in a file or directory name.
const INVALID_CHARS: [char; 7] = ['<', '>', ':', '"', '|', '?', '*'];

/// Validates a single path component such as a project name, a blueprint name,
/// or one entry of a blueprint's `directories` tree.
///
/// `label` names the kind of value in error messages, for example
/// `"project name"` or ``"blueprint entry"``.
///
/// Leading dots are allowed so names such as `.gitignore` stay valid, and
/// names containing dots are allowed so `v1.2` or `archive.tar.gz` keep their
/// file extension.
pub(crate) fn validate_component(raw: &str, label: &str) -> Result<()> {
    if raw.is_empty() {
        bail!("{label} must not be empty");
    }

    if raw == "." || raw == ".." {
        bail!("{label} `{raw}` cannot be `.` or `..`");
    }

    if raw.contains('/') || raw.contains('\\') {
        bail!("{label} `{raw}` must be a single path component");
    }

    // Defense in depth: `components()` also rejects absolute paths, drive
    // prefixes, and any separator the explicit check above missed.
    let mut components = Path::new(raw).components();
    if !matches!(components.next(), Some(Component::Normal(_))) || components.next().is_some() {
        bail!("{label} `{raw}` must be a single path component");
    }

    if let Some(ch) = raw.chars().find(|ch| ch.is_control()) {
        bail!(
            "{label} `{}` contains a control character ({:#04x})",
            raw,
            u32::from(ch)
        );
    }

    if let Some(ch) = raw.chars().find(|ch| INVALID_CHARS.contains(ch)) {
        bail!("{label} `{raw}` contains an invalid character `{ch}`");
    }

    if raw.ends_with('.') || raw.ends_with(' ') {
        bail!("{label} `{raw}` must not end with a dot or space");
    }

    // Windows reserves the base name even when an extension follows it, so
    // `CON.txt` is rejected along with `CON`. Dotfiles have an empty base and
    // are therefore never reserved.
    let base = raw.split('.').next().unwrap_or(raw).to_ascii_uppercase();
    if RESERVED_NAMES.contains(&base.as_str()) {
        bail!("{label} `{raw}` uses the reserved device name `{base}`; choose a different name");
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::validate_component;

    fn error(raw: &str) -> String {
        validate_component(raw, "name")
            .expect_err(&format!("`{raw}` should be rejected"))
            .to_string()
    }

    #[test]
    fn accepts_portable_single_component_names() {
        for name in [
            "my-app",
            "README",
            ".gitignore",
            "v1.2",
            "archive.tar.gz",
            "a b",
            "CONSOLE",
            "COM10",
            "LPT10",
            "_private",
        ] {
            validate_component(name, "name")
                .unwrap_or_else(|err| panic!("`{name}` should be valid: {err}"));
        }
    }

    #[test]
    fn rejects_empty_dot_and_parent_names() {
        assert!(error("").contains("must not be empty"));
        assert!(error(".").contains("cannot be `.` or `..`"));
        assert!(error("..").contains("cannot be `.` or `..`"));
    }

    #[test]
    fn rejects_separators_and_absolute_paths() {
        for value in ["a/b", "a\\b", "/abs", "../evil", "..\\evil", "C:\\tmp"] {
            assert!(
                error(value).contains("single path component"),
                "unexpected message for `{value}`: {}",
                error(value)
            );
        }
    }

    #[test]
    fn rejects_trailing_dot_or_space() {
        for value in ["foo.", "foo ", "a.b."] {
            assert!(
                error(value).contains("must not end with a dot or space"),
                "unexpected message for `{value}`: {}",
                error(value)
            );
        }
    }

    #[test]
    fn rejects_windows_invalid_characters() {
        for ch in ['<', '>', ':', '"', '|', '?', '*'] {
            let value = format!("a{ch}b");
            assert!(
                error(&value).contains(&format!("invalid character `{ch}`")),
                "unexpected message for `{value}`: {}",
                error(&value)
            );
        }
    }

    #[test]
    fn rejects_control_characters() {
        assert!(error("a\u{0}b").contains("control character"));
        assert!(error("a\nb").contains("control character"));
    }

    #[test]
    fn rejects_reserved_device_names_in_any_case_or_extension() {
        for value in [
            "CON", "con", "Con.txt", "PRN", "AUX", "NUL", "COM1", "lpt9", "CLOCK$",
        ] {
            assert!(
                error(value).contains("reserved device name"),
                "unexpected message for `{value}`: {}",
                error(value)
            );
        }
    }

    #[test]
    fn errors_name_the_label_and_value() {
        let err = validate_component("a/b", "blueprint name")
            .unwrap_err()
            .to_string();

        assert!(err.contains("blueprint name"), "message was: {err}");
        assert!(err.contains("a/b"), "message was: {err}");
    }
}
