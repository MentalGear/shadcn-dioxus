//! Component names, and the one guard every deletion under the components root goes through.
//!
//! A component name becomes a directory name (`<components root>/<name>`) and a `pub mod <name>;`
//! line, so it is accepted only as one or more of `a-z`, `0-9` and `_`. Every entry point parses a
//! name into [`ComponentName`] before it reaches a path: the argument list of `add`, `remove` and
//! `update`, the `name` of an installable component in a registry manifest, and the component keys of
//! the lock file. [`remove_dir_within`] and [`remove_file_within`] are the second line: a deletion
//! happens only for a strict descendant of the root it names, even if a name check is ever bypassed.

use anyhow::{bail, Context, Result};
use std::path::{Component, Path};

/// The rule, spelled once for every message.
const RULE: &str = "a component name is one or more of a-z, 0-9 and _";

/// A component name: `[a-z0-9_]+`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ComponentName(String);

impl ComponentName {
    pub fn parse(raw: &str) -> Result<Self> {
        if raw.is_empty()
            || !raw
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        {
            bail!("Invalid component name '{raw}': {RULE}");
        }
        Ok(Self(raw.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// `target` is `root` plus one or more plain names (no `..`, no `.`), or an error naming both.
fn check_spelling(root: &Path, target: &Path) -> Result<()> {
    let refused = || {
        format!(
            "Refusing to delete '{}': it is not strictly inside '{}'",
            target.display(),
            root.display()
        )
    };
    let Ok(rel) = target.strip_prefix(root) else {
        bail!(refused());
    };
    if rel.as_os_str().is_empty() || !rel.components().all(|c| matches!(c, Component::Normal(_))) {
        bail!(refused());
    }
    Ok(())
}

/// Check that `target` is a strict descendant of `root`, by its spelling and by where its parent really
/// is (a symlinked parent that leaves `root` is refused). The target itself is not followed.
fn check_within(root: &Path, target: &Path) -> Result<()> {
    check_spelling(root, target)?;
    let parent = target.parent().context("path without a parent")?;
    let real_root = std::fs::canonicalize(root)
        .with_context(|| format!("Failed to resolve {}", root.display()))?;
    let real_parent = std::fs::canonicalize(parent)
        .with_context(|| format!("Failed to resolve {}", parent.display()))?;
    if !real_parent.starts_with(&real_root) {
        bail!(
            "Refusing to delete '{}': it resolves outside '{}'",
            target.display(),
            root.display()
        );
    }
    Ok(())
}

/// `remove_dir_all(dir)`, refused unless `dir` is a strict descendant of `root`.
pub fn remove_dir_within(root: &Path, dir: &Path) -> Result<()> {
    check_within(root, dir)?;
    std::fs::remove_dir_all(dir).with_context(|| format!("Failed to remove {}", dir.display()))
}

/// `remove_file(file)`, refused unless `file` is a strict descendant of `root`.
pub fn remove_file_within(root: &Path, file: &Path) -> Result<()> {
    check_within(root, file)?;
    std::fs::remove_file(file).with_context(|| format!("Failed to remove {}", file.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_the_registry_style_names() {
        for ok in ["button", "date_picker", "h1", "a", "_x"] {
            assert_eq!(ComponentName::parse(ok).unwrap().as_str(), ok);
        }
    }

    #[test]
    fn rejects_paths_and_everything_outside_the_rule() {
        for bad in [
            "",
            "..",
            ".",
            "../../victim",
            "/abs/path",
            "a/b",
            "a\\b",
            "Button",
            "a-b",
            "a b",
            "a\0b",
            "é",
            "a.",
            "~",
        ] {
            let err = ComponentName::parse(bad).unwrap_err().to_string();
            assert!(
                err.contains(&format!("'{bad}'")) && err.contains("a-z, 0-9 and _"),
                "{err}"
            );
        }
    }

    #[test]
    fn deletion_is_refused_outside_or_at_the_root() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("src/components");
        std::fs::create_dir_all(root.join("ok")).unwrap();
        let victim = tmp.path().join("victim");
        std::fs::create_dir_all(&victim).unwrap();
        std::fs::write(victim.join("SENTINEL"), "keep").unwrap();
        for target in [
            root.clone(),
            root.join(".."),
            root.join("../../victim"),
            victim.clone(),
            tmp.path().to_path_buf(),
        ] {
            let err = remove_dir_within(&root, &target).unwrap_err().to_string();
            assert!(err.starts_with("Refusing to delete"), "{err}");
        }
        assert!(victim.join("SENTINEL").is_file() && root.join("ok").is_dir());
        remove_dir_within(&root, &root.join("ok")).unwrap();
        assert!(!root.join("ok").exists());
    }

    #[cfg(unix)]
    #[test]
    fn a_symlinked_parent_that_leaves_the_root_is_refused() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("components");
        let outside = tmp.path().join("outside");
        std::fs::create_dir_all(outside.join("victim")).unwrap();
        std::fs::create_dir_all(&root).unwrap();
        std::os::unix::fs::symlink(&outside, root.join("link")).unwrap();
        let err = remove_dir_within(&root, &root.join("link/victim")).unwrap_err();
        assert!(err.to_string().contains("resolves outside"), "{err}");
        assert!(outside.join("victim").is_dir());
    }
}
