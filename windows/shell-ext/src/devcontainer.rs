//! Pure, cross-platform devcontainer logic. Mirrors the Python core
//! (`src/devcontainer_context_menu/devcontainer.py`).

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

/// Read `workspaceFolder` from the resolved config, else `/workspaces/<name>`.
/// On any read/parse error, falls back to the default (matches Python).
pub fn container_workspace(folder: &Path) -> String {
    let default = format!(
        "/workspaces/{}",
        folder.file_name().and_then(|n| n.to_str()).unwrap_or("")
    );

    for path in config_candidates(folder) {
        if !path.exists() {
            continue;
        }
        if let Ok(raw) = std::fs::read_to_string(&path) {
            let stripped = strip_jsonc_comments(&raw);
            if let Ok(value) = serde_json::from_str::<serde_json::Value>(&stripped) {
                if let Some(ws) = value.get("workspaceFolder").and_then(|v| v.as_str()) {
                    return ws.to_string();
                }
            }
        }
        // Found a file but no usable workspaceFolder — stop searching.
        break;
    }
    default
}

use std::fmt::Write as _;

/// Lowercase hex of the given bytes (matches Python `.hex()`).
pub fn hex_encode(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(s, "{b:02x}");
    }
    s
}

/// The host filesystem path string VS Code expects in the dev-container URI.
/// Canonicalizes when possible; on Windows strips the `\\?\` verbatim prefix
/// so the hex matches a normal drive path (parity with the PS1 ProviderPath).
pub fn host_path_string(folder: &Path) -> String {
    let canonical = std::fs::canonicalize(folder).unwrap_or_else(|_| folder.to_path_buf());
    let s = canonical.to_string_lossy().to_string();
    s.strip_prefix(r"\\?\").map(str::to_string).unwrap_or(s)
}

/// Build the `vscode-remote://dev-container+<hex><workspace>` URI.
pub fn build_folder_uri(folder: &Path) -> String {
    let hex = hex_encode(host_path_string(folder).as_bytes());
    let workspace = container_workspace(folder);
    format!("vscode-remote://dev-container+{hex}{workspace}")
}

/// VS Code fallback path used when `code` is not on PATH (parity with PS1).
pub const CODE_FALLBACK: &str = r"C:\Program Files\Microsoft VS Code\bin\code.cmd";

/// Resolve the `code` launcher. `which` looks up a command on PATH (returns the
/// resolved path); `exists` checks a literal path. Injected for testability.
pub fn resolve_code_command(
    which: impl Fn(&str) -> Option<String>,
    exists: impl Fn(&str) -> bool,
) -> Option<String> {
    if let Some(found) = which("code") {
        return Some(found);
    }
    if exists(CODE_FALLBACK) {
        return Some(CODE_FALLBACK.to_string());
    }
    None
}

/// Resolve the `devcontainer` CLI. `which` looks it up on PATH. Injected for
/// testability; returns None when the CLI is absent (no fallback path —
/// unlike `code`, the CLI has no standard install location).
pub fn resolve_devcontainer_command(which: impl Fn(&str) -> Option<String>) -> Option<String> {
    which("devcontainer")
}

/// Prefer an interactive login bash; fall back to sh. Mirrors the Python
/// `SHELL_SELECTION`. Reused by `build_terminal_shell_command`.
pub const SHELL_SELECTION: &str = "command -v bash >/dev/null 2>&1 && exec bash -l || exec sh -l";

/// Wrap a string in POSIX single quotes (same intent as Python `shlex.quote`):
/// close-quote, escaped quote, reopen. Note: for strings containing a single
/// quote this produces a different *byte sequence* than `shlex.quote`
/// (`'\''` vs `'"'"'`) — both are POSIX-equivalent, so the two surfaces behave
/// identically; only the literal command text differs.
fn sh_single_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// Single-line shell command for a spawned terminal: bring the container up,
/// exec a shell, and keep the window open on failure. Mirrors the Python
/// `build_terminal_shell_command`.
pub fn build_terminal_shell_command(folder: &Path) -> String {
    let quoted = sh_single_quote(&folder.to_string_lossy());
    let up = format!("devcontainer up --workspace-folder {quoted}");
    let exec_ = format!(
        "devcontainer exec --workspace-folder {quoted} /bin/sh -c {}",
        sh_single_quote(SHELL_SELECTION)
    );
    let hint = sh_single_quote(
        "devcontainer CLI not found or container failed to start. \
         Install '@devcontainers/cli' and check the config.",
    );
    let tail = format!("{{ echo {hint}; printf \"Press Enter to close...\"; read _; }}");
    format!("{up} && {exec_} || {tail}")
}

/// Escape every `;` as `\;` for a command passed to `wt.exe`. Windows Terminal
/// re-scans its command-line for `;` as a tab/pane separator, even inside a
/// single quoted argument (documented defect microsoft/terminal#13264 — the docs
/// require `\;`). The error tail of `build_terminal_shell_command` contains bare
/// `;`, so without this wt truncates the command on `devcontainer up` failure —
/// exactly when the "Press Enter to close" UX matters. Only applied to the
/// wt.exe branch; `cmd.exe` does not special-case `;`.
fn escape_wt_semicolons(cmd: &str) -> String {
    cmd.replace(';', "\\;")
}

/// Pure gate for the terminal command's visibility: enabled only when a config
/// is present AND the CLI is available. `cli_available` is a lazy closure so the
/// PATH probe is skipped (short-circuited) for non-devcontainer folders.
pub fn terminal_state(has_config: bool, cli_available: impl Fn() -> bool) -> bool {
    has_config && cli_available()
}

/// Cached presence check for the `devcontainer` CLI. The first call runs the
/// real PATH lookup; the result is memoized for the life of the process (the
/// DLL stays loaded while explorer.exe runs), so subsequent right-clicks are
/// free. Installing the CLI mid-session requires an Explorer restart to appear.
#[cfg(windows)]
pub fn devcontainer_cli_available() -> bool {
    use std::sync::OnceLock;
    static CACHE: OnceLock<bool> = OnceLock::new();
    *CACHE.get_or_init(|| resolve_devcontainer_command(|name| which_on_path(name)).is_some())
}

/// Pure launch plan for the terminal command: choose `wt.exe` vs `cmd.exe` and
/// build its argv. The `wt.exe` branch escapes `;` (see `escape_wt_semicolons`);
/// the `cmd.exe` branch passes the command verbatim. Cross-platform so it is
/// unit-testable on Linux; the thin spawn wrapper below is Windows-only.
pub fn terminal_launch_plan(wt_available: bool, folder: &Path) -> (String, Vec<String>) {
    let shell_cmd = build_terminal_shell_command(folder);
    if wt_available {
        let wt_cmd = escape_wt_semicolons(&shell_cmd);
        (
            "wt.exe".to_string(),
            vec!["sh".to_string(), "-c".to_string(), wt_cmd],
        )
    } else {
        (
            "cmd.exe".to_string(),
            vec![
                "/c".to_string(),
                "sh".to_string(),
                "-c".to_string(),
                shell_cmd,
            ],
        )
    }
}

/// Spawn the default shell inside the container via Windows Terminal. Launch
/// `wt.exe` (no profile arg -> the configured default shell) running the shell
/// command; fall back to `cmd.exe` when `wt.exe` is absent. CLI presence is
/// already enforced by `GetState`, so this does not re-check it.
///
/// Assumes `sh` is on PATH (in both the wt.exe and cmd.exe branches it is the
/// interpreter for the `&&`/`||` shell command). Git for Windows or WSL — which
/// any devcontainer user has — provides it; if `sh` is genuinely absent the
/// window opens and closes with no diagnostic, an accepted edge case.
#[cfg(windows)]
pub fn open_in_devcontainer_terminal(folder: &Path) -> Result<(), String> {
    use std::process::Command;

    let (program, args) = terminal_launch_plan(which_on_path("wt").is_some(), folder);
    // NOTE: the caller (`invoke_terminal`) discards this Err, so the message text
    // is non-behavioral; parity with the two original messages is not required.
    Command::new(&program)
        .args(&args)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Failed to launch {program}: {e}"))
}

/// Pure launch plan for the GUI command: resolve the `code` launcher and build
/// its argv. `which`/`exists` are injected so the plan is testable without a
/// real PATH/FS. Cross-platform — the thin spawn wrapper below is Windows-only.
pub fn code_launch_plan(
    folder: &Path,
    which: impl Fn(&str) -> Option<String>,
    exists: impl Fn(&str) -> bool,
) -> Result<(String, Vec<String>), String> {
    let code = resolve_code_command(which, exists).ok_or_else(|| {
        "VS Code not found. Install VS Code and ensure 'code' is in PATH.".to_string()
    })?;
    let uri = build_folder_uri(folder);
    Ok((code, vec!["--folder-uri".to_string(), uri]))
}

/// Launch `code --folder-uri <uri>` for the given folder. Windows-only spawn.
/// Returns `Err` with a human-readable message if VS Code can't be found or
/// the process can't start; callers surface that via a message box.
#[cfg(windows)]
pub fn open_in_devcontainer(folder: &Path) -> Result<(), String> {
    use std::process::Command;

    let (program, args) = code_launch_plan(
        folder,
        |name| which_on_path(name),
        |p| Path::new(p).exists(),
    )?;
    Command::new(program)
        .args(&args)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Failed to launch VS Code: {e}"))
}

/// Executable extensions probed on PATH, in order. `.cmd`/`.exe` come first
/// because `@devcontainers/cli` installs as `devcontainer.cmd` and VS Code as
/// `code.cmd` — this saves a stat per PATH dir on the common success path.
const PATH_EXTS: [&str; 4] = [".cmd", ".exe", "", ".bat"];

/// Pure PATH search: first `dir/name+ext` (in PATH_EXTS order) for which
/// `is_file` is true. Injected `is_file` keeps it testable without a real FS.
#[cfg_attr(not(windows), allow(dead_code))]
fn which_in_dirs(dirs: &[PathBuf], name: &str, is_file: impl Fn(&Path) -> bool) -> Option<String> {
    for dir in dirs {
        for ext in PATH_EXTS {
            let candidate = dir.join(format!("{name}{ext}"));
            if is_file(&candidate) {
                return Some(candidate.to_string_lossy().to_string());
            }
        }
    }
    None
}

/// Minimal PATH lookup for `code`/`devcontainer` and their Windows extensions.
#[cfg(windows)]
fn which_on_path(name: &str) -> Option<String> {
    let path = std::env::var_os("PATH")?;
    let dirs: Vec<PathBuf> = std::env::split_paths(&path).collect();
    which_in_dirs(&dirs, name, |p| p.is_file())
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
        assert_eq!(
            strip_jsonc_comments("// comment\n{\"a\": 1}"),
            "\n{\"a\": 1}"
        );
    }

    #[test]
    fn strip_jsonc_block_comment() {
        assert_eq!(
            strip_jsonc_comments(r#"/* comment */{"a": 1}"#),
            r#"{"a": 1}"#
        );
    }

    #[test]
    fn strip_jsonc_inline_line_comment() {
        assert_eq!(
            strip_jsonc_comments(r#"{"a": 1} // trailing"#),
            r#"{"a": 1} "#
        );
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
        let parsed: serde_json::Value = serde_json::from_str(&strip_jsonc_comments(text)).unwrap();
        assert_eq!(parsed["name"], "test");
    }

    #[test]
    fn workspace_no_config() {
        let dir = tempdir();
        let expected = format!(
            "/workspaces/{}",
            dir.path().file_name().unwrap().to_str().unwrap()
        );
        assert_eq!(container_workspace(dir.path()), expected);
    }

    #[test]
    fn workspace_from_devcontainer_subdir() {
        let dir = tempdir();
        let dc = dir.path().join(".devcontainer");
        std::fs::create_dir(&dc).unwrap();
        std::fs::write(
            dc.join("devcontainer.json"),
            r#"{"workspaceFolder": "/app"}"#,
        )
        .unwrap();
        assert_eq!(container_workspace(dir.path()), "/app");
    }

    #[test]
    fn workspace_from_root_json() {
        let dir = tempdir();
        std::fs::write(
            dir.path().join("devcontainer.json"),
            r#"{"workspaceFolder": "/myapp"}"#,
        )
        .unwrap();
        assert_eq!(container_workspace(dir.path()), "/myapp");
    }

    #[test]
    fn workspace_prefers_subdir_over_root() {
        let dir = tempdir();
        let dc = dir.path().join(".devcontainer");
        std::fs::create_dir(&dc).unwrap();
        std::fs::write(
            dc.join("devcontainer.json"),
            r#"{"workspaceFolder": "/subdir"}"#,
        )
        .unwrap();
        std::fs::write(
            dir.path().join("devcontainer.json"),
            r#"{"workspaceFolder": "/root"}"#,
        )
        .unwrap();
        assert_eq!(container_workspace(dir.path()), "/subdir");
    }

    #[test]
    fn workspace_no_workspace_folder_key() {
        let dir = tempdir();
        std::fs::write(dir.path().join("devcontainer.json"), r#"{"name": "mydev"}"#).unwrap();
        let expected = format!(
            "/workspaces/{}",
            dir.path().file_name().unwrap().to_str().unwrap()
        );
        assert_eq!(container_workspace(dir.path()), expected);
    }

    #[test]
    fn workspace_jsonc_comments_parsed() {
        let dir = tempdir();
        let dc = dir.path().join(".devcontainer");
        std::fs::create_dir(&dc).unwrap();
        std::fs::write(
            dc.join("devcontainer.json"),
            "// header\n{\"workspaceFolder\": \"/app\"}",
        )
        .unwrap();
        assert_eq!(container_workspace(dir.path()), "/app");
    }

    #[test]
    fn workspace_malformed_json_falls_back() {
        let dir = tempdir();
        std::fs::write(dir.path().join("devcontainer.json"), "{not valid json").unwrap();
        let expected = format!(
            "/workspaces/{}",
            dir.path().file_name().unwrap().to_str().unwrap()
        );
        assert_eq!(container_workspace(dir.path()), expected);
    }

    #[test]
    fn build_folder_uri_format() {
        let dir = tempdir();
        let uri = build_folder_uri(dir.path());
        let host = host_path_string(dir.path());
        let expected_hex = hex_encode(host.as_bytes());
        let name = dir.path().file_name().unwrap().to_str().unwrap();
        assert_eq!(
            uri,
            format!("vscode-remote://dev-container+{expected_hex}/workspaces/{name}")
        );
    }

    #[test]
    fn build_folder_uri_uses_workspace_folder() {
        let dir = tempdir();
        std::fs::write(
            dir.path().join("devcontainer.json"),
            r#"{"workspaceFolder": "/custom"}"#,
        )
        .unwrap();
        let uri = build_folder_uri(dir.path());
        assert!(uri.ends_with("/custom"));
    }

    #[test]
    fn hex_encode_is_lowercase() {
        assert_eq!(hex_encode(b"/ab"), "2f6162");
    }

    #[test]
    fn resolve_code_prefers_path_hit() {
        let resolved = resolve_code_command(|_| Some("C:\\path\\code.cmd".into()), |_| false);
        assert_eq!(resolved.as_deref(), Some("C:\\path\\code.cmd"));
    }

    #[test]
    fn resolve_code_falls_back_to_program_files() {
        let resolved = resolve_code_command(|_| None, |p| p == CODE_FALLBACK);
        assert_eq!(resolved.as_deref(), Some(CODE_FALLBACK));
    }

    #[test]
    fn resolve_code_none_when_missing() {
        let resolved = resolve_code_command(|_| None, |_| false);
        assert_eq!(resolved, None);
    }

    #[test]
    fn which_in_dirs_prefers_cmd_over_exe() {
        // Both .cmd and .exe "exist"; .cmd must win (probe order).
        let dirs = vec![PathBuf::from("/fake/bin")];
        let found = which_in_dirs(&dirs, "devcontainer", |p| {
            let s = p.to_string_lossy();
            s.ends_with("devcontainer.cmd") || s.ends_with("devcontainer.exe")
        });
        assert!(found.unwrap().ends_with("devcontainer.cmd"));
    }

    #[test]
    fn which_in_dirs_resolves_cmd_only() {
        let dirs = vec![PathBuf::from("/fake/bin")];
        let found = which_in_dirs(&dirs, "devcontainer", |p| {
            p.to_string_lossy().ends_with("devcontainer.cmd")
        });
        assert!(found.unwrap().ends_with("devcontainer.cmd"));
    }

    #[test]
    fn which_in_dirs_none_when_no_match() {
        let dirs = vec![PathBuf::from("/fake/bin")];
        let found = which_in_dirs(&dirs, "devcontainer", |_| false);
        assert_eq!(found, None);
    }

    #[test]
    fn resolve_devcontainer_prefers_path_hit() {
        let resolved = resolve_devcontainer_command(|_| Some("C:\\path\\devcontainer.cmd".into()));
        assert_eq!(resolved.as_deref(), Some("C:\\path\\devcontainer.cmd"));
    }

    #[test]
    fn resolve_devcontainer_none_when_missing() {
        let resolved = resolve_devcontainer_command(|_| None);
        assert_eq!(resolved, None);
    }

    #[test]
    fn build_terminal_shell_command_has_up_exec_and_selection() {
        let dir = tempdir();
        let cmd = build_terminal_shell_command(dir.path());
        assert!(cmd.contains("devcontainer up --workspace-folder"));
        assert!(cmd.contains("devcontainer exec --workspace-folder"));
        assert!(cmd.contains("command -v bash"));
        assert!(cmd.contains("exec bash -l"));
        assert!(cmd.contains("exec sh -l"));
    }

    #[test]
    fn wt_command_has_no_bare_semicolons() {
        let dir = tempdir();
        let raw = build_terminal_shell_command(dir.path());
        // Sanity: the raw command really does contain semicolons to escape.
        assert!(raw.contains(';'));
        let escaped = escape_wt_semicolons(&raw);
        let chars: Vec<char> = escaped.chars().collect();
        for (i, c) in chars.iter().enumerate() {
            if *c == ';' {
                assert!(
                    i > 0 && chars[i - 1] == '\\',
                    "bare (unescaped) semicolon at index {i} in: {escaped}"
                );
            }
        }
    }

    #[test]
    fn terminal_state_true_when_config_and_cli() {
        assert!(terminal_state(true, || true));
    }

    #[test]
    fn terminal_state_false_when_no_config_and_skips_cli_check() {
        use std::cell::Cell;
        let called = Cell::new(false);
        let result = terminal_state(false, || {
            called.set(true);
            true
        });
        assert!(!result);
        // Short-circuit: the CLI closure must NOT run when has_config is false.
        assert!(!called.get());
    }

    #[test]
    fn terminal_state_false_when_cli_missing() {
        assert!(!terminal_state(true, || false));
    }

    #[test]
    fn code_launch_plan_builds_folder_uri_args() {
        let dir = tempdir();
        let (program, args) =
            code_launch_plan(dir.path(), |_| Some("C:\\vs\\code.cmd".into()), |_| false).unwrap();
        assert_eq!(program, "C:\\vs\\code.cmd");
        assert_eq!(args[0], "--folder-uri");
        assert!(args[1].starts_with("vscode-remote://dev-container+"));
    }

    #[test]
    fn code_launch_plan_errs_when_code_missing() {
        let dir = tempdir();
        let err = code_launch_plan(dir.path(), |_| None, |_| false).unwrap_err();
        assert!(err.contains("VS Code not found"));
    }

    #[test]
    fn terminal_launch_plan_wt_branch_escapes_semicolons() {
        let dir = tempdir();
        let (program, args) = terminal_launch_plan(true, dir.path());
        assert_eq!(program, "wt.exe");
        assert_eq!(args[0], "sh");
        assert_eq!(args[1], "-c");
        // wt.exe branch must not contain bare (unescaped) semicolons.
        let chars: Vec<char> = args[2].chars().collect();
        for (i, c) in chars.iter().enumerate() {
            if *c == ';' {
                assert!(i > 0 && chars[i - 1] == '\\', "bare semicolon at {i}");
            }
        }
    }

    #[test]
    fn terminal_launch_plan_cmd_branch_is_verbatim() {
        let dir = tempdir();
        let (program, args) = terminal_launch_plan(false, dir.path());
        assert_eq!(program, "cmd.exe");
        assert_eq!(args[0], "/c");
        assert_eq!(args[1], "sh");
        assert_eq!(args[2], "-c");
        // cmd.exe branch receives the raw command, which contains bare semicolons.
        assert!(args[3].contains(';'));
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

#[cfg(all(test, windows))]
mod win_tests {
    use super::*;
    use std::sync::Mutex;

    /// Serializes tests that mutate the process-global PATH.
    ///
    /// PATH is process-global and `cargo test` runs tests on parallel
    /// threads, so any future Windows test in this crate that reads or
    /// mutates PATH (e.g. `devcontainer_cli_available()` or a
    /// `DevcontainerCommand::terminal()` state predicate) must also take
    /// this lock, or it may observe another test's mutated PATH.
    static PATH_GUARD: Mutex<()> = Mutex::new(());

    /// Restores the process-global PATH on drop, so a panicking assertion
    /// cannot leave the mutated PATH behind for other tests in this binary.
    struct PathRestore(std::ffi::OsString);
    impl Drop for PathRestore {
        fn drop(&mut self) {
            std::env::set_var("PATH", &self.0);
        }
    }

    /// Minimal unique temp dir; removed on drop, so a panicking assertion
    /// cannot leak it.
    struct Tmp(PathBuf);
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    impl Tmp {
        fn path(&self) -> &Path {
            &self.0
        }
    }

    fn tmpdir() -> Tmp {
        let mut p = std::env::temp_dir();
        p.push(format!(
            "odc-spawn-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&p).unwrap();
        Tmp(p)
    }

    #[test]
    fn open_spawns_resolved_code_with_folder_uri() {
        let _guard = PATH_GUARD.lock().unwrap();

        // A fake `code.cmd` on PATH that records its argv to a sentinel file.
        let bindir = tmpdir();
        let sentinel = bindir.path().join("args.txt");
        let batch = format!("@echo %* > \"{}\"\r\n", sentinel.display());
        std::fs::write(bindir.path().join("code.cmd"), batch).unwrap();

        let folder = tmpdir();

        let saved = std::env::var_os("PATH").unwrap_or_default();
        let new_path = format!("{};{}", bindir.path().display(), saved.to_string_lossy());
        let _restore = PathRestore(saved);
        std::env::set_var("PATH", &new_path);

        open_in_devcontainer(folder.path()).unwrap();

        // Spawn is async; poll for the sentinel (up to ~20s). A cold cmd.exe
        // plus Defender scanning a freshly written .cmd on a GitHub runner
        // can exceed 5s.
        let mut contents = String::new();
        for _ in 0..200 {
            if let Ok(s) = std::fs::read_to_string(&sentinel) {
                if !s.trim().is_empty() {
                    contents = s;
                    break;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }

        assert!(
            !contents.is_empty(),
            "fake code.cmd sentinel never appeared within 20s"
        );
        assert!(contents.contains("--folder-uri"), "argv was: {contents}");
        assert!(
            contents.contains("vscode-remote://dev-container+"),
            "argv was: {contents}"
        );
    }
}
