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

/// Remove `//` and `/* */` comments from JSONC, leaving string contents intact.
/// Character-by-character port of the Python implementation.
pub fn strip_jsonc_comments(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut result = String::with_capacity(text.len());
    let mut i = 0;
    let mut in_string = false;

    while i < chars.len() {
        let c = chars[i];
        if in_string {
            if c == '\\' && i + 1 < chars.len() {
                result.push(c);
                result.push(chars[i + 1]);
                i += 2;
                continue;
            }
            if c == '"' {
                in_string = false;
            }
            result.push(c);
        } else if c == '"' {
            in_string = true;
            result.push(c);
        } else if c == '/' && i + 1 < chars.len() && chars[i + 1] == '/' {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        } else if c == '/' && i + 1 < chars.len() && chars[i + 1] == '*' {
            i += 2;
            while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            i += 2;
            continue;
        } else {
            result.push(c);
        }
        i += 1;
    }
    result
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

    #[test]
    fn strip_jsonc_plain_json() {
        assert_eq!(strip_jsonc_comments(r#"{"a": 1}"#), r#"{"a": 1}"#);
    }

    #[test]
    fn strip_jsonc_line_comment() {
        assert_eq!(strip_jsonc_comments("// comment\n{\"a\": 1}"), "\n{\"a\": 1}");
    }

    #[test]
    fn strip_jsonc_block_comment() {
        assert_eq!(strip_jsonc_comments(r#"/* comment */{"a": 1}"#), r#"{"a": 1}"#);
    }

    #[test]
    fn strip_jsonc_inline_line_comment() {
        assert_eq!(strip_jsonc_comments(r#"{"a": 1} // trailing"#), r#"{"a": 1} "#);
    }

    #[test]
    fn strip_jsonc_url_in_string_not_stripped() {
        let text = r#"{"url": "http://example.com"}"#;
        assert_eq!(strip_jsonc_comments(text), text);
    }

    #[test]
    fn strip_jsonc_block_markers_in_string_not_stripped() {
        let text = r#"{"key": "/* not a comment */"}"#;
        assert_eq!(strip_jsonc_comments(text), text);
    }

    #[test]
    fn strip_jsonc_escaped_quote_in_string() {
        let text = r#"{"key": "value \"quoted\""}"#;
        assert_eq!(strip_jsonc_comments(text), text);
    }

    #[test]
    fn strip_jsonc_result_is_valid_json() {
        let text = "// header\n{\"name\": \"test\" /* , \"unused\": 1 */}";
        let parsed: serde_json::Value =
            serde_json::from_str(&strip_jsonc_comments(text)).unwrap();
        assert_eq!(parsed["name"], "test");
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
