//! Pure, cross-platform devcontainer logic. Mirrors the Python core
//! (`src/code_devcontainer/devcontainer.py`).

use std::path::{Path, PathBuf};

/// The two known locations for a devcontainer config, in resolution order.
pub fn config_candidates(folder: &Path) -> [PathBuf; 2] {
    [
        folder.join(".devcontainer").join("devcontainer.json"),
        folder.join("devcontainer.json"),
    ]
}

/// True if the folder contains a devcontainer config in a known location.
pub fn has_config(folder: &Path) -> bool {
    config_candidates(folder).iter().any(|p| p.exists())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_config_false_when_none() {
        let dir = tempdir();
        assert!(!has_config(dir.path()));
    }

    #[test]
    fn has_config_true_for_devcontainer_subdir() {
        let dir = tempdir();
        let dc = dir.path().join(".devcontainer");
        std::fs::create_dir(&dc).unwrap();
        std::fs::write(dc.join("devcontainer.json"), "{}").unwrap();
        assert!(has_config(dir.path()));
    }

    #[test]
    fn has_config_true_for_root_json() {
        let dir = tempdir();
        std::fs::write(dir.path().join("devcontainer.json"), "{}").unwrap();
        assert!(has_config(dir.path()));
    }

    /// Minimal throwaway temp dir helper (avoids a dev-dependency).
    fn tempdir() -> TempDir {
        let mut base = std::env::temp_dir();
        let unique = format!(
            "odc-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        base.push(unique);
        std::fs::create_dir_all(&base).unwrap();
        TempDir { path: base }
    }

    /// RAII temp dir; removes itself on drop.
    struct TempDir {
        path: PathBuf,
    }
    impl TempDir {
        fn path(&self) -> &Path {
            &self.path
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }
}
