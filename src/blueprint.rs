use crate::validate::validate_component;
use anyhow::{Context, bail};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct BlueprintDef {
    #[serde(default)]
    pub directories: Vec<FsEntry>,
    #[serde(default)]
    pub scripts: Vec<String>,
    /// Optional metadata, accepted now and displayed by later releases.
    #[allow(dead_code)] // Read by the metadata display work in a later phase.
    pub description: Option<String>,
    #[allow(dead_code)]
    pub author: Option<String>,
    #[allow(dead_code)]
    pub version: Option<String>,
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
    let blueprint: BlueprintDef =
        serde_yaml::from_str(source).context("failed to parse blueprint YAML")?;

    // `deny_unknown_fields` catches typos, so an empty result here means the
    // blueprint is intentionally empty. Scaffolding nothing is never useful.
    if blueprint.directories.is_empty() && blueprint.scripts.is_empty() {
        bail!("blueprint defines no directories or scripts");
    }

    Ok(blueprint)
}

/// Flattens `entries` into a [`ScaffoldPlan`], validating every component and
/// rejecting duplicate or conflicting paths.
pub fn build_plan(entries: &[FsEntry]) -> anyhow::Result<ScaffoldPlan> {
    let mut plan = ScaffoldPlan::default();
    let mut seen: BTreeMap<String, (PathBuf, NodeKind)> = BTreeMap::new();

    collect(entries, Path::new(""), &mut plan, &mut seen)?;

    Ok(plan)
}

fn collect(
    entries: &[FsEntry],
    base: &Path,
    plan: &mut ScaffoldPlan,
    seen: &mut BTreeMap<String, (PathBuf, NodeKind)>,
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

fn collision_key(path: &Path) -> String {
    path.components()
        .map(|component| component.as_os_str().to_string_lossy().to_lowercase())
        .collect::<Vec<_>>()
        .join("/")
}

fn register(
    path: &Path,
    kind: NodeKind,
    seen: &mut BTreeMap<String, (PathBuf, NodeKind)>,
) -> anyhow::Result<()> {
    let key = collision_key(path);
    if let Some((existing_path, existing_kind)) = seen.get(&key) {
        let same_path = existing_path == path;
        let same_kind = *existing_kind == kind;

        match (same_path, same_kind) {
            (true, true) => bail!(
                "blueprint defines `{}` twice as a {}",
                path.display(),
                kind.label()
            ),
            (true, false) => bail!(
                "blueprint path `{}` is used as both a file and a directory",
                path.display()
            ),
            (false, true) => bail!(
                "blueprint paths `{}` and `{}` collide on case-insensitive filesystems; \
                 both are declared as a {}",
                existing_path.display(),
                path.display(),
                kind.label()
            ),
            (false, false) => bail!(
                "blueprint paths `{}` and `{}` collide on case-insensitive filesystems \
                 as both a file and a directory",
                existing_path.display(),
                path.display()
            ),
        }
    }

    seen.insert(key, (path.to_path_buf(), kind));
    Ok(())
}

/// Paths created by [`apply_plan`], in creation order.
///
/// Used to undo a failed run without deleting anything that existed before it.
#[derive(Debug, Default)]
pub struct Created {
    pub dirs: Vec<PathBuf>,
    pub files: Vec<PathBuf>,
}

impl Created {
    /// Removes the recorded entries, newest first.
    ///
    /// Directories are removed only when empty, so script output and other
    /// untracked content are left in place.
    pub fn rollback(&self) {
        for file in self.files.iter().rev() {
            if let Err(err) = std::fs::remove_file(file) {
                eprintln!("warning: could not remove `{}`: {err}", file.display());
            }
        }

        for dir in self.dirs.iter().rev() {
            if let Err(err) = std::fs::remove_dir(dir) {
                eprintln!("warning: could not remove `{}`: {err}", dir.display());
            }
        }
    }
}

/// Creates the planned directories and empty files under `root`.
///
/// Existing directories are reused. Existing files are skipped when `force` is
/// set and are an error otherwise, so this function never truncates a file.
/// Everything created is recorded in `created` for rollback.
pub fn apply_plan(
    plan: &ScaffoldPlan,
    root: &Path,
    force: bool,
    created: &mut Created,
) -> anyhow::Result<()> {
    for relative in &plan.dirs {
        let dir = root.join(relative);
        match std::fs::symlink_metadata(&dir) {
            Ok(meta) if meta.is_dir() => {}
            Ok(_) => bail!(
                "cannot create directory `{}`: the path already exists and is not a directory",
                dir.display()
            ),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                std::fs::create_dir(&dir)
                    .with_context(|| format!("could not create dir `{}`", dir.display()))?;
                created.dirs.push(dir);
            }
            Err(err) => {
                return Err(err).with_context(|| format!("could not inspect `{}`", dir.display()));
            }
        }
    }

    for relative in &plan.files {
        let file = root.join(relative);
        match std::fs::symlink_metadata(&file) {
            Ok(meta) if meta.is_file() && force => {
                eprintln!("Skipping existing file `{}`", file.display());
            }
            Ok(meta) if meta.is_file() => bail!(
                "file `{}` already exists; refusing to overwrite it",
                file.display()
            ),
            Ok(meta) if meta.is_dir() => bail!(
                "cannot create file `{}`: the path already exists and is a directory",
                file.display()
            ),
            Ok(_) => bail!(
                "cannot create file `{}`: the path already exists and is not a regular file",
                file.display()
            ),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                std::fs::File::create_new(&file)
                    .with_context(|| format!("could not create file `{}`", file.display()))?;
                created.files.push(file);
            }
            Err(err) => {
                return Err(err).with_context(|| format!("could not inspect `{}`", file.display()));
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{BlueprintDef, FsEntry, build_plan, parse_source};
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

        assert_eq!(
            plan.dirs,
            [
                PathBuf::from("src"),
                PathBuf::from("src").join("components")
            ]
        );
        assert_eq!(
            plan.files,
            [
                PathBuf::from("src").join("components").join("Button.js"),
                PathBuf::from("src").join("main.js"),
                PathBuf::from("README.txt"),
            ]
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
    fn rejects_case_only_path_collisions() {
        let err = build_plan(&directories("directories:\n  - README.md\n  - readme.md\n"))
            .expect_err("case-only file collisions should fail");
        assert!(
            err.to_string().contains("case-insensitive"),
            "message was: {err}"
        );
        assert!(
            err.to_string().contains("README.md") && err.to_string().contains("readme.md"),
            "message should name both paths: {err}"
        );

        let err = build_plan(&directories(
            "directories:\n  - src:\n      - a.js\n  - SRC:\n      - b.js\n",
        ))
        .expect_err("case-only directory collisions should fail");
        assert!(
            err.to_string().contains("case-insensitive"),
            "message was: {err}"
        );

        let err = build_plan(&directories("directories:\n  - src.txt\n  - SRC.txt: []\n"))
            .expect_err("case-only file/directory collisions should fail");
        assert!(
            err.to_string().contains("case-insensitive")
                && err.to_string().contains("both a file and a directory"),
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

    #[test]
    fn parse_rejects_unknown_top_level_fields() {
        let err =
            parse_source("directorie:\n  - main.js\n").expect_err("a misspelled field should fail");

        let message = format!("{err:#}");
        assert!(message.contains("unknown field"), "message was: {message}");
    }

    #[test]
    fn parse_rejects_blueprints_without_entries() {
        let err = parse_source("directories: []\nscripts: []\n")
            .expect_err("an empty blueprint should fail");

        assert!(
            err.to_string().contains("no directories or scripts"),
            "message was: {err}"
        );
    }

    #[test]
    fn parse_accepts_scripts_only_blueprints_and_metadata() {
        let blueprint = parse_source(
            "description: demo\nauthor: me\nversion: \"1.0\"\n\
             directories: []\nscripts:\n  - echo ok\n",
        )
        .expect("scripts-only blueprints should parse");

        assert!(blueprint.directories.is_empty());
        assert_eq!(blueprint.scripts, ["echo ok"]);
        assert_eq!(blueprint.description.as_deref(), Some("demo"));
        assert_eq!(blueprint.author.as_deref(), Some("me"));
        assert_eq!(blueprint.version.as_deref(), Some("1.0"));
    }
}
