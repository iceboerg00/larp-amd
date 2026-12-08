//! Rule #1, enforced at runtime: game-derived data never lands in the repo.
//!
//! Everything larp produces from the user's files (converted assets,
//! prepared images, shader caches, crash dumps) is as much "from the game"
//! as the files themselves. Every tool that writes such output must call
//! [`ensure_outside_repo`] on the destination first.

use std::path::{Component, Path, PathBuf};

/// Marker file at the root of the source tree.
pub const ROOT_MARKER: &str = ".larp-root";

/// The source tree this binary was compiled from.
fn compiled_workspace_root() -> PathBuf {
    // crates/larp-core -> workspace root
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

#[derive(Debug, thiserror::Error)]
pub enum PolicyError {
    #[error(
        "refusing to use {path} for game-derived data: it is inside the larp source tree \
         ({root}). Keep game files, caches and outputs outside the repository"
    )]
    InsideRepo { path: PathBuf, root: PathBuf },
    #[error("cannot resolve {path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
}

/// Returns `Ok` only if `path` is outside every larp source tree.
///
/// `path` does not have to exist yet. Two checks are made:
/// 1. it is not below the source tree this binary was built from;
/// 2. none of its ancestors contains the [`ROOT_MARKER`] file (catches
///    other clones/copies of the repository).
pub fn ensure_outside_repo(path: &Path) -> Result<(), PolicyError> {
    let resolved = resolve(path)?;

    if let Ok(root) = std::fs::canonicalize(compiled_workspace_root())
        && root.join(ROOT_MARKER).is_file()
        && resolved.starts_with(&root)
    {
        return Err(PolicyError::InsideRepo {
            path: path.to_path_buf(),
            root,
        });
    }

    for ancestor in resolved.ancestors() {
        if ancestor.join(ROOT_MARKER).is_file() {
            return Err(PolicyError::InsideRepo {
                path: path.to_path_buf(),
                root: ancestor.to_path_buf(),
            });
        }
    }
    Ok(())
}

/// Canonicalizes the longest existing prefix of `path` and re-appends the
/// rest, so that paths which do not exist yet can still be compared.
fn resolve(path: &Path) -> Result<PathBuf, PolicyError> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|source| PolicyError::Io {
                path: path.to_path_buf(),
                source,
            })?
            .join(path)
    };

    let mut existing = absolute.as_path();
    let mut rest = Vec::new();
    loop {
        match std::fs::canonicalize(existing) {
            Ok(canon) => {
                let mut out = canon;
                for component in rest.iter().rev() {
                    out.push(component);
                }
                return Ok(normalize(&out));
            }
            Err(source) => match (existing.parent(), existing.components().next_back()) {
                (Some(parent), Some(comp @ (Component::Normal(_) | Component::ParentDir))) => {
                    rest.push(comp.as_os_str().to_os_string());
                    existing = parent;
                }
                (Some(parent), Some(Component::CurDir)) => {
                    existing = parent;
                }
                _ => {
                    return Err(PolicyError::Io {
                        path: path.to_path_buf(),
                        source,
                    });
                }
            },
        }
    }
}

/// Removes `.` and resolves `..` lexically (only used on the non-existing tail).
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn unique_temp_dir(label: &str) -> PathBuf {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "larp-policy-test-{label}-{}-{n}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn refuses_paths_inside_compiled_repo() {
        let root = compiled_workspace_root();
        assert!(matches!(
            ensure_outside_repo(&root),
            Err(PolicyError::InsideRepo { .. })
        ));
        assert!(matches!(
            ensure_outside_repo(&root.join("nonexistent-cache").join("nested")),
            Err(PolicyError::InsideRepo { .. })
        ));
    }

    #[test]
    fn refuses_paths_under_other_repo_marker() {
        let dir = unique_temp_dir("marker");
        std::fs::write(dir.join(ROOT_MARKER), b"").unwrap();

        assert!(matches!(
            ensure_outside_repo(&dir.join("sub").join("file")),
            Err(PolicyError::InsideRepo { .. })
        ));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn allows_paths_outside_repo_including_nonexistent_parent_segments() {
        let dir = unique_temp_dir("outside");

        assert!(ensure_outside_repo(&dir).is_ok());
        assert!(ensure_outside_repo(&dir.join("cache").join("shaders")).is_ok());
        // Non-existent intermediate directory followed by `..` must still resolve.
        assert!(ensure_outside_repo(&dir.join("does-not-exist").join("..").join("cache")).is_ok());
        assert!(ensure_outside_repo(&dir.join("does-not-exist").join("..")).is_ok());
        assert!(ensure_outside_repo(&dir.join(".").join("does-not-exist").join(".")).is_ok());

        // Escaping through a non-existent directory back into a repo must still be caught.
        let fake_repo = dir.join("clone");
        std::fs::create_dir_all(&fake_repo).unwrap();
        std::fs::write(fake_repo.join(ROOT_MARKER), b"").unwrap();
        assert!(matches!(
            ensure_outside_repo(&dir.join("missing").join("..").join("clone").join("out")),
            Err(PolicyError::InsideRepo { .. })
        ));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
