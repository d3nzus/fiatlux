//! Snapshot and restore a directory tree around a forced scaffold run.
//!
//! `--force` reuses an existing project directory, and blueprint scripts can
//! modify pre-existing files or create arbitrary output. Before running such a
//! run, the existing tree is copied to a sibling backup. A failed run swaps the
//! backup back into place, restoring modified files and removing untracked
//! output; a successful run discards the backup.

use anyhow::{Context, bail};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// A backup of an existing directory taken before mutating it.
#[derive(Debug)]
pub struct Snapshot {
    original: PathBuf,
    backup: PathBuf,
}

impl Snapshot {
    /// Copies `original` to a hidden sibling directory.
    pub fn capture(original: &Path) -> anyhow::Result<Self> {
        let parent = original
            .parent()
            .context("cannot snapshot a directory without a parent")?;
        let name = original
            .file_name()
            .context("cannot snapshot a directory without a name")?
            .to_string_lossy();

        let backup = create_unique_dir(parent, &format!(".{name}.fiatlux-backup"))
            .with_context(|| format!("could not create a backup for `{}`", original.display()))?;

        if let Err(err) = copy_children(original, &backup) {
            let _ = fs::remove_dir_all(&backup);
            return Err(err)
                .with_context(|| format!("could not snapshot `{}`", original.display()));
        }

        Ok(Self {
            original: original.to_path_buf(),
            backup,
        })
    }

    /// Removes the backup after a successful run.
    pub fn discard(self) -> anyhow::Result<()> {
        fs::remove_dir_all(&self.backup)
            .with_context(|| format!("could not remove backup `{}`", self.backup.display()))
    }

    /// Replaces the current directory with the captured backup.
    pub fn restore(self) -> anyhow::Result<()> {
        let parent = self
            .original
            .parent()
            .context("cannot restore a directory without a parent")?;
        let failed = unused_sibling(parent, ".fiatlux-failed")?;

        fs::rename(&self.original, &failed).with_context(|| {
            format!(
                "could not move failed directory `{}` aside",
                self.original.display()
            )
        })?;

        if let Err(err) = fs::rename(&self.backup, &self.original) {
            let _ = fs::rename(&failed, &self.original);
            return Err(err).with_context(|| {
                format!(
                    "could not restore `{}`; backup remains at `{}`",
                    self.original.display(),
                    self.backup.display()
                )
            });
        }

        if let Err(err) = fs::remove_dir_all(&failed) {
            eprintln!(
                "warning: could not remove replaced directory `{}`: {err}",
                failed.display()
            );
        }

        Ok(())
    }
}

fn copy_children(from: &Path, to: &Path) -> anyhow::Result<()> {
    for entry in fs::read_dir(from)
        .with_context(|| format!("could not read directory `{}`", from.display()))?
    {
        let entry =
            entry.with_context(|| format!("could not read an entry in `{}`", from.display()))?;
        copy_tree(&entry.path(), &to.join(entry.file_name()))?;
    }

    Ok(())
}

fn copy_tree(src: &Path, dst: &Path) -> anyhow::Result<()> {
    let meta = fs::symlink_metadata(src)
        .with_context(|| format!("could not inspect `{}`", src.display()))?;
    let file_type = meta.file_type();

    if file_type.is_symlink() {
        copy_symlink(src, dst)
            .with_context(|| format!("could not copy symlink `{}`", src.display()))?;
    } else if file_type.is_dir() {
        fs::create_dir(dst)
            .with_context(|| format!("could not create backup dir `{}`", dst.display()))?;
        copy_children(src, dst)?;
    } else if file_type.is_file() {
        fs::copy(src, dst).with_context(|| {
            format!(
                "could not copy `{}` to backup `{}`",
                src.display(),
                dst.display()
            )
        })?;
    } else {
        bail!(
            "cannot snapshot unsupported filesystem entry `{}`",
            src.display()
        );
    }

    Ok(())
}

#[cfg(unix)]
fn copy_symlink(src: &Path, dst: &Path) -> io::Result<()> {
    let target = fs::read_link(src)?;
    std::os::unix::fs::symlink(target, dst)
}

#[cfg(windows)]
fn copy_symlink(src: &Path, dst: &Path) -> io::Result<()> {
    let target = fs::read_link(src)?;
    let is_dir = fs::metadata(src).map(|meta| meta.is_dir()).unwrap_or(false);
    if is_dir {
        std::os::windows::fs::symlink_dir(target, dst)
    } else {
        std::os::windows::fs::symlink_file(target, dst)
    }
}

#[cfg(not(any(unix, windows)))]
fn copy_symlink(src: &Path, _dst: &Path) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        format!("cannot copy symlink `{}` on this platform", src.display()),
    ))
}

fn create_unique_dir(parent: &Path, stem: &str) -> anyhow::Result<PathBuf> {
    for attempt in 0..10_000 {
        let candidate = parent.join(format!("{stem}-{}-{attempt}", std::process::id()));
        match fs::create_dir(&candidate) {
            Ok(()) => return Ok(candidate),
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(err) => {
                return Err(err)
                    .with_context(|| format!("could not create `{}`", candidate.display()));
            }
        }
    }

    bail!(
        "could not allocate a unique backup directory in `{}`",
        parent.display()
    )
}

fn unused_sibling(parent: &Path, stem: &str) -> anyhow::Result<PathBuf> {
    for attempt in 0..10_000 {
        let candidate = parent.join(format!("{stem}-{}-{attempt}", std::process::id()));
        match fs::symlink_metadata(&candidate) {
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(candidate),
            Ok(_) => continue,
            Err(err) => {
                return Err(err)
                    .with_context(|| format!("could not inspect `{}`", candidate.display()));
            }
        }
    }

    bail!(
        "could not allocate a unique temporary path in `{}`",
        parent.display()
    )
}
