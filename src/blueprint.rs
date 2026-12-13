use crate::validate::validate_component;
use anyhow::{Context, bail};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Deserialize, Default)]
pub struct BlueprintDef {
    #[serde(default)]
    pub directories: Vec<FsEntry>,
    #[serde(default)]
    pub scripts: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum FsEntry {
    File(String),
    Dir(BTreeMap<String, Vec<FsEntry>>),
}

/// Whether a planned path is a file or a directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NodeKind {
    File,
    Dir,
}

impl NodeKind {
    fn label(self) -> &'static str {
        match self {
            Self::File => "file",
            Self::Dir => "directory",
        }
    }
}

/// A flattened, validated blueprint tree, relative to the project root.
///
/// Directories are stored parents-first and files in blueprint order, so
/// applying the plan never needs to consult a map with unstable iteration.
#[derive(Debug, Default)]
pub struct ScaffoldPlan {
    pub dirs: Vec<PathBuf>,
    pub files: Vec<PathBuf>,
}

pub fn parse_source(source: &str) -> anyhow::Result<BlueprintDef> {
    // Deserializing into `serde_yaml::Value` first makes serde_yaml run its
    // duplicate-key detection on every mapping in the document. Without this,
    // the nested `FsEntry::Dir` maps are buffered through serde's untagged
    // machinery and duplicate keys silently keep the last value.
    serde_yaml::from_str::<serde_yaml::Value>(source).context("failed to parse blueprint YAML")?;

    // Parse the source again so type errors keep their line and column.
    serde_yaml::from_str(source).context("failed to parse blueprint YAML")
}

/// Flattens `entries` into a [`ScaffoldPlan`], validating every component and
/// rejecting duplicate or conflicting paths.
pub fn build_plan(entries: &[FsEntry]) -> anyhow::Result<ScaffoldPlan> {
    let mut plan = ScaffoldPlan::default();
    let mut seen: BTreeMap<PathBuf, NodeKind> = BTreeMap::new();

    collect(entries, Path::new(""), &mut plan, &mut seen)?;

    Ok(plan)
}

fn collect(
    entries: &[FsEntry],
    base: &Path,
    plan: &mut ScaffoldPlan,
    seen: &mut BTreeMap<PathBuf, NodeKind>,
) -> anyhow::Result<()> {
    for entry in entries {
        match entry {
            FsEntry::File(raw) => {
                // Validate the raw name before the `.txt` fallback so a name
                // that is only unsafe because of its extension is still
                // rejected.
                validate_component(raw, "blueprint file name")?;
                let name = if raw.contains('.') {
                    raw.clone()
                } else {
                    format!("{raw}.txt")
                };
                let path = base.join(name);
                register(&path, NodeKind::File, seen)?;
                plan.files.push(path);
            }
            FsEntry::Dir(children) => {
                for (raw, child_entries) in children {
                    validate_component(raw, "blueprint directory name")?;
                    let path = base.join(raw);
                    register(&path, NodeKind::Dir, seen)?;
                    plan.dirs.push(path.clone());
                    collect(child_entries, &path, plan, seen)?;
                }
            }
        }
    }

    Ok(())
}

fn register(
    path: &Path,
    kind: NodeKind,
    seen: &mut BTreeMap<PathBuf, NodeKind>,
) -> anyhow::Result<()> {
    match seen.get(path) {
        Some(existing) if *existing == kind => bail!(
            "blueprint defines `{}` twice as a {}",
            path.display(),
            kind.label()
        ),
        Some(_) => bail!(
            "blueprint path `{}` is used as both a file and a directory",
            path.display()
        ),
        None => {
            seen.insert(path.to_path_buf(), kind);
            Ok(())
        }
    }
}

/// Creates the planned directories and empty files under `root`.
///
/// The caller is expected to have created `root` and to remove it on failure;
/// this function does not overwrite files.
pub fn apply_plan(plan: &ScaffoldPlan, root: &Path) -> anyhow::Result<()> {
    for relative in &plan.dirs {
        let dir = root.join(relative);
        std::fs::create_dir_all(&dir)
            .with_context(|| format!("could not create dir `{}`", dir.display()))?;
    }

    for relative in &plan.files {
        let file = root.join(relative);
        std::fs::File::create_new(&file)
            .with_context(|| format!("could not create file `{}`", file.display()))?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{BlueprintDef, FsEntry, build_plan};
    use std::path::PathBuf;

    fn directories(yaml: &str) -> Vec<FsEntry> {
        serde_yaml::from_str::<BlueprintDef>(yaml)
            .expect("test blueprint should parse")
            .directories
    }

    fn paths(values: &[PathBuf]) -> Vec<String> {
        values
            .iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn flattens_nested_entries_parents_first() {
        let plan = build_plan(&directories(
            "directories:\n\
             \x20 - src:\n\
             \x20     - components:\n\
             \x20         - Button.js\n\
             \x20     - main.js\n\
             \x20 - README\n",
        ))
        .expect("plan should build");

        assert_eq!(paths(&plan.dirs), ["src", "src/components"]);
        assert_eq!(
            paths(&plan.files),
            ["src/components/Button.js", "src/main.js", "README.txt"]
        );
    }

    #[test]
    fn keeps_dotfiles_and_dotted_names() {
        let plan = build_plan(&directories(
            "directories:\n  - .gitignore\n  - v1.2\n  - archive.tar.gz\n",
        ))
        .expect("plan should build");

        assert_eq!(paths(&plan.files), [".gitignore", "v1.2", "archive.tar.gz"]);
    }

    #[test]
    fn rejects_duplicate_file_paths_after_the_txt_fallback() {
        let err = build_plan(&directories("directories:\n  - TODO\n  - TODO.txt\n"))
            .expect_err("duplicate file paths should fail");

        assert!(
            err.to_string().contains("twice as a file"),
            "message was: {err}"
        );
    }

    #[test]
    fn rejects_duplicate_directory_paths() {
        let err = build_plan(&directories(
            "directories:\n  - src:\n      - a.js\n  - src:\n      - b.js\n",
        ))
        .expect_err("duplicate directory paths should fail");

        assert!(
            err.to_string().contains("twice as a directory"),
            "message was: {err}"
        );
    }

    #[test]
    fn rejects_file_and_directory_conflicts() {
        let err = build_plan(&directories("directories:\n  - src.txt\n  - src.txt: []\n"))
            .expect_err("file/directory conflicts should fail");

        assert!(
            err.to_string().contains("both a file and a directory"),
            "message was: {err}"
        );
    }

    #[test]
    fn rejects_invalid_entry_names_before_the_fallback() {
        let err = build_plan(&directories("directories:\n  - ../escape\n"))
            .expect_err("traversing file names should fail");
        assert!(
            err.to_string().contains("blueprint file name"),
            "message was: {err}"
        );

        let err = build_plan(&directories("directories:\n  - ../escape: []\n"))
            .expect_err("traversing directory names should fail");
        assert!(
            err.to_string().contains("blueprint directory name"),
            "message was: {err}"
        );
    }
}
