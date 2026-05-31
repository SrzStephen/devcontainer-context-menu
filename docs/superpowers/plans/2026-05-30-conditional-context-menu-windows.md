# Conditional "Open in Devcontainer" — Windows Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** Replace the Windows PowerShell context-menu integration with a Rust COM shell extension (`IExplorerCommand`) that shows "Open in Devcontainer" only when the clicked folder contains a devcontainer config.

**Architecture:** A new Cargo crate `windows/shell-ext/` builds a single `cdylib` DLL. Pure, cross-platform logic (config detection, JSONC stripping, workspace resolution, URI building) lives in `devcontainer.rs` and is fully TDD'd with `cargo test` on Linux. Windows-only COM plumbing (`IExplorerCommand`, class factory, DLL exports, launch) lives behind `#[cfg(windows)]` and is verified by the Windows CI build compiling plus a manual smoke test. The Inno Setup installer writes `HKCU` CLSID + `ExplorerCommandHandler` registry keys instead of static verbs and ships the DLL instead of the PS1.

**Tech Stack:** Rust (edition 2021), `serde_json`, the `windows` crate (windows-rs), Inno Setup, GitHub Actions.

---

## Pre-flight (read before starting)

- The branch `feat/conditional-context-menu` already contains the **Linux** side
  (committed) plus uncommitted working-tree changes to `README.md`,
  `nautilus/...`, `src/code_devcontainer/devcontainer.py`,
  `tests/test_devcontainer.py`, `debian/build.sh`, `justfile`. **Confirm those
  are committed (or intentionally staged) before starting** so this plan's
  commits stay scoped to the Windows work:

  ```bash
  cd /home/stephen/code/windows_devcontainer
  git status
  ```

- The single fixed CLSID GUID for the shell extension, generated once for this
  feature, is:

  ```
  {7B9E4C2A-1F3D-4E5A-8C6B-9D0E1F2A3B4C}
  ```

  It appears in `com.rs` (as `GUID::from_u128(0x7b9e4c2a_1f3d_4e5a_8c6b_9d0e1f2a3b4c)`)
  and in `installer.iss` (as `{{7B9E4C2A-1F3D-4E5A-8C6B-9D0E1F2A3B4C}`). Use this
  exact value in both places — do not regenerate.

- `cargo`/`rustc` 1.96 are available in this container (`cargo --version`). The
  pure-logic tests run here; the COM code only compiles for
  `x86_64-pc-windows-msvc` and is exercised in CI / manual smoke test.

---

## File Structure

New files (all under `windows/shell-ext/`):

- `Cargo.toml` — crate manifest. `cdylib`, `serde_json`, target-gated `windows` crate.
- `src/devcontainer.rs` — pure, cross-platform logic. Mirrors the Python core. Unit-tested on Linux.
- `src/com.rs` — `#[cfg(windows)]` COM `IExplorerCommand` impl + class factory.
- `src/lib.rs` — crate root: `mod devcontainer; #[cfg(windows)] mod com;` plus the `#[cfg(windows)]` DLL exports (`DllGetClassObject`, `DllCanUnloadNow`).
- `.gitignore` — ignore `target/`.

Modified files:

- `windows/installer.iss` — ship DLL, write CLSID + `ExplorerCommandHandler` keys.
- `.github/workflows/ci.yml` — replace `test-powershell` job with a Rust job.
- `.github/workflows/release.yml` — build the DLL on a Windows runner, hand it to the installer build.
- `justfile` — add `test-rust`, fold into `test`, remove `test-windows`.
- `README.md` — collapse the Windows section to the single installer path.

Removed files:

- `windows/open-devcontainer.ps1`
- `windows/open-devcontainer.Tests.ps1`

---

## Task 1: Scaffold the crate

**Files:**
- Create: `windows/shell-ext/Cargo.toml`
- Create: `windows/shell-ext/src/lib.rs`
- Create: `windows/shell-ext/.gitignore`

- [x] **Step 1: Create the manifest**

Create `windows/shell-ext/Cargo.toml`:

```toml
[package]
name = "open-devcontainer"
version = "0.1.0"
edition = "2021"
publish = false

[lib]
name = "open_devcontainer"
crate-type = ["cdylib"]

[dependencies]
serde_json = "1"

[target.'cfg(windows)'.dependencies]
windows = { version = "0.58", features = [
    "implement",
    "Win32_Foundation",
    "Win32_System_Com",
    "Win32_UI_Shell",
    "Win32_UI_WindowsAndMessaging",
] }
windows-core = "0.58"
```

- [x] **Step 2: Create a minimal lib root so the crate compiles**

Create `windows/shell-ext/src/lib.rs`:

```rust
//! `open_devcontainer` — Windows Explorer shell extension that adds a
//! conditional "Open in Devcontainer" command.

mod devcontainer;

#[cfg(windows)]
mod com;
```

- [x] **Step 3: Ignore build output**

Create `windows/shell-ext/.gitignore`:

```gitignore
/target
```

- [x] **Step 4: Add an empty module so `lib.rs` resolves**

Create `windows/shell-ext/src/devcontainer.rs` with a placeholder that Task 2 replaces:

```rust
//! Pure, cross-platform devcontainer logic. Mirrors the Python core.
```

- [x] **Step 5: Verify the crate builds (Linux)**

Run: `cargo build --manifest-path windows/shell-ext/Cargo.toml`
Expected: PASS (only `devcontainer` is compiled on Linux; the `com` module is `#[cfg(windows)]`).

- [x] **Step 6: Commit**

```bash
git add windows/shell-ext/Cargo.toml windows/shell-ext/src/lib.rs windows/shell-ext/src/devcontainer.rs windows/shell-ext/.gitignore
git commit -m "feat(windows): scaffold open-devcontainer shell-ext crate"
```

---

## Task 2: Pure logic — `config_candidates` + `has_config`

**Files:**
- Modify: `windows/shell-ext/src/devcontainer.rs`

- [x] **Step 1: Write the failing tests**

Replace the contents of `windows/shell-ext/src/devcontainer.rs` with:

```rust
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
```

- [x] **Step 2: Run tests to verify they pass**

Run: `cargo test --manifest-path windows/shell-ext/Cargo.toml`
Expected: PASS (3 tests). The functions and helper are written together because the test harness needs the `TempDir` helper; this is the project's chosen no-dev-dependency pattern.

- [x] **Step 3: Commit**

```bash
git add windows/shell-ext/src/devcontainer.rs
git commit -m "feat(windows): has_config + config_candidates with tests"
```

---

## Task 3: Pure logic — `strip_jsonc_comments`

**Files:**
- Modify: `windows/shell-ext/src/devcontainer.rs`

- [x] **Step 1: Write the failing tests**

Add these tests inside the existing `mod tests { ... }` block in
`windows/shell-ext/src/devcontainer.rs` (above the helper `fn tempdir`):

```rust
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
```

- [x] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path windows/shell-ext/Cargo.toml`
Expected: FAIL — `cannot find function strip_jsonc_comments in this scope`.

- [x] **Step 3: Implement `strip_jsonc_comments`**

Add this public function to `windows/shell-ext/src/devcontainer.rs` (after `has_config`, before `#[cfg(test)]`):

```rust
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
```

- [x] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path windows/shell-ext/Cargo.toml`
Expected: PASS (11 tests total).

- [x] **Step 5: Commit**

```bash
git add windows/shell-ext/src/devcontainer.rs
git commit -m "feat(windows): strip_jsonc_comments with tests"
```

---

## Task 4: Pure logic — `container_workspace`

**Files:**
- Modify: `windows/shell-ext/src/devcontainer.rs`

- [x] **Step 1: Write the failing tests**

Add inside `mod tests { ... }` (above the `tempdir` helper):

```rust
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
        std::fs::write(dc.join("devcontainer.json"), r#"{"workspaceFolder": "/app"}"#).unwrap();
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
        std::fs::write(dc.join("devcontainer.json"), r#"{"workspaceFolder": "/subdir"}"#).unwrap();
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
```

- [x] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path windows/shell-ext/Cargo.toml`
Expected: FAIL — `cannot find function container_workspace in this scope`.

- [x] **Step 3: Implement `container_workspace`**

Add to `windows/shell-ext/src/devcontainer.rs` (after `strip_jsonc_comments`):

```rust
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
```

- [x] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path windows/shell-ext/Cargo.toml`
Expected: PASS (18 tests total).

- [x] **Step 5: Commit**

```bash
git add windows/shell-ext/src/devcontainer.rs
git commit -m "feat(windows): container_workspace with tests"
```

---

## Task 5: Pure logic — `build_folder_uri` (with host path normalization)

**Files:**
- Modify: `windows/shell-ext/src/devcontainer.rs`

- [x] **Step 1: Write the failing tests**

Add inside `mod tests { ... }` (above the `tempdir` helper):

```rust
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
```

- [x] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path windows/shell-ext/Cargo.toml`
Expected: FAIL — `cannot find function build_folder_uri` / `hex_encode` / `host_path_string`.

- [x] **Step 3: Implement `hex_encode`, `host_path_string`, `build_folder_uri`**

Add to `windows/shell-ext/src/devcontainer.rs` (after `container_workspace`):

```rust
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
```

- [x] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path windows/shell-ext/Cargo.toml`
Expected: PASS (21 tests total).

- [x] **Step 5: Commit**

```bash
git add windows/shell-ext/src/devcontainer.rs
git commit -m "feat(windows): build_folder_uri with host path normalization"
```

---

## Task 6: Launch logic — `open_in_devcontainer`

**Files:**
- Modify: `windows/shell-ext/src/devcontainer.rs`

This is cross-platform-compilable command construction; the actual spawn is
`#[cfg(windows)]`. We unit-test the resolver (`resolve_code_command`) which is
pure given an environment lookup.

- [x] **Step 1: Write the failing tests**

Add inside `mod tests { ... }` (above the `tempdir` helper):

```rust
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
```

- [x] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path windows/shell-ext/Cargo.toml`
Expected: FAIL — `cannot find function resolve_code_command` / `CODE_FALLBACK`.

- [x] **Step 3: Implement the resolver**

Add to `windows/shell-ext/src/devcontainer.rs` (after `build_folder_uri`):

```rust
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
```

- [x] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path windows/shell-ext/Cargo.toml`
Expected: PASS (24 tests total).

- [x] **Step 5: Add the Windows spawn wrapper (not unit-tested on Linux)**

Add to `windows/shell-ext/src/devcontainer.rs` (after `resolve_code_command`):

```rust
/// Launch `code --folder-uri <uri>` for the given folder. Windows-only spawn.
/// Returns `Err` with a human-readable message if VS Code can't be found or
/// the process can't start; callers surface that via a message box.
#[cfg(windows)]
pub fn open_in_devcontainer(folder: &Path) -> Result<(), String> {
    use std::process::Command;

    let code = resolve_code_command(
        |name| which_on_path(name),
        |p| Path::new(p).exists(),
    )
    .ok_or_else(|| {
        "VS Code not found. Install VS Code and ensure 'code' is in PATH.".to_string()
    })?;

    let uri = build_folder_uri(folder);
    Command::new(code)
        .args(["--folder-uri", &uri])
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Failed to launch VS Code: {e}"))
}

/// Minimal PATH lookup for `code`/`code.cmd`/`code.exe` on Windows.
#[cfg(windows)]
fn which_on_path(name: &str) -> Option<String> {
    let path = std::env::var_os("PATH")?;
    let exts = ["", ".cmd", ".exe", ".bat"];
    for dir in std::env::split_paths(&path) {
        for ext in exts {
            let candidate = dir.join(format!("{name}{ext}"));
            if candidate.is_file() {
                return Some(candidate.to_string_lossy().to_string());
            }
        }
    }
    None
}
```

- [x] **Step 6: Verify Linux build + tests still pass**

Run: `cargo test --manifest-path windows/shell-ext/Cargo.toml`
Expected: PASS (24 tests; the `#[cfg(windows)]` spawn code is not compiled on Linux).

- [x] **Step 7: Commit**

```bash
git add windows/shell-ext/src/devcontainer.rs
git commit -m "feat(windows): code resolver (tested) + windows spawn wrapper"
```

---

## Task 7: COM `IExplorerCommand` implementation

**Files:**
- Create: `windows/shell-ext/src/com.rs`

> **Windows-only, not compilable on Linux.** The signatures of the
> `IExplorerCommand_Impl` trait methods depend on the exact `windows` crate
> version (0.58 assumed). When the Windows CI build (Task 11) reports trait
> mismatches, adjust the method signatures/types to match the version's
> generated trait — the *logic* below is correct; only the FFI shapes may shift.
> Reference: windows-rs `IExplorerCommand` and the `#[implement]` macro.

- [x] **Step 1: Write `com.rs`**

Create `windows/shell-ext/src/com.rs`:

```rust
//! Windows COM plumbing: an `IExplorerCommand` whose visibility depends on
//! whether the clicked folder has a devcontainer config.

use std::path::PathBuf;

use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};

use crate::devcontainer;

/// Fixed CLSID for this shell extension. See plan pre-flight.
pub const CLSID_OPEN_DEVCONTAINER: GUID =
    GUID::from_u128(0x7b9e4c2a_1f3d_4e5a_8c6b_9d0e1f2a3b4c);

const MENU_TITLE: PCWSTR = w!("Open in Devcontainer");

/// The `IExplorerCommand` implementation.
#[implement(IExplorerCommand)]
pub struct OpenDevcontainerCommand;

impl IExplorerCommand_Impl for OpenDevcontainerCommand_Impl {
    fn GetTitle(&self, _items: Ref<IShellItemArray>) -> Result<PWSTR> {
        // Return a heap copy; Explorer frees it with CoTaskMemFree.
        Ok(copy_to_pwstr(MENU_TITLE))
    }

    fn GetIcon(&self, _items: Ref<IShellItemArray>) -> Result<PWSTR> {
        Err(E_NOTIMPL.into())
    }

    fn GetToolTip(&self, _items: Ref<IShellItemArray>) -> Result<PWSTR> {
        Err(E_NOTIMPL.into())
    }

    fn GetCanonicalName(&self) -> Result<GUID> {
        Ok(CLSID_OPEN_DEVCONTAINER)
    }

    fn GetState(&self, items: Ref<IShellItemArray>, _slow: BOOL) -> Result<u32> {
        match clicked_folder(items.as_ref()) {
            Some(path) if devcontainer::has_config(&path) => Ok(ECS_ENABLED.0 as u32),
            _ => Ok(ECS_HIDDEN.0 as u32),
        }
    }

    fn Invoke(&self, items: Ref<IShellItemArray>, _ctx: Ref<IBindCtx>) -> Result<()> {
        if let Some(path) = clicked_folder(items.as_ref()) {
            if let Err(message) = devcontainer::open_in_devcontainer(&path) {
                show_error(&message);
            }
        }
        Ok(())
    }

    fn GetFlags(&self) -> Result<u32> {
        Ok(ECF_DEFAULT.0 as u32)
    }

    fn EnumSubCommands(&self) -> Result<IEnumExplorerCommand> {
        Err(E_NOTIMPL.into())
    }
}

/// Extract the first selected item's filesystem path. For a background click
/// Explorer passes the folder itself as the single item.
fn clicked_folder(items: Option<&IShellItemArray>) -> Option<PathBuf> {
    let items = items?;
    unsafe {
        if items.GetCount().ok()? == 0 {
            return None;
        }
        let item = items.GetItemAt(0).ok()?;
        let pwstr = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path = pwstr.to_string().ok()?;
        CoTaskMemFree(Some(pwstr.0 as *const _));
        Some(PathBuf::from(path))
    }
}

/// Allocate a CoTaskMem copy of a wide string for return to the shell.
fn copy_to_pwstr(src: PCWSTR) -> PWSTR {
    unsafe {
        let len = src.len(); // number of UTF-16 units, excluding NUL
        let bytes = (len + 1) * std::mem::size_of::<u16>();
        let dst = CoTaskMemAlloc(bytes) as *mut u16;
        if dst.is_null() {
            return PWSTR::null();
        }
        std::ptr::copy_nonoverlapping(src.0, dst, len);
        *dst.add(len) = 0;
        PWSTR(dst)
    }
}

/// Show a modal error message box (parity with the PS1's `throw`).
fn show_error(message: &str) {
    let wide: Vec<u16> = message.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        MessageBoxW(
            None,
            PCWSTR(wide.as_ptr()),
            w!("Open in Devcontainer"),
            MB_OK | MB_ICONERROR,
        );
    }
}
```

- [x] **Step 2: Verify Linux build is unaffected**

Run: `cargo build --manifest-path windows/shell-ext/Cargo.toml`
Expected: PASS (`com` is `#[cfg(windows)]`, skipped on Linux).

- [x] **Step 3: Commit**

```bash
git add windows/shell-ext/src/com.rs
git commit -m "feat(windows): IExplorerCommand impl with conditional GetState"
```

---

## Task 8: Class factory + DLL exports

**Files:**
- Modify: `windows/shell-ext/src/lib.rs`

> **Windows-only, not compilable on Linux.** Same version-sensitivity caveat as
> Task 7 — adjust FFI shapes if the Windows build reports trait mismatches.

- [x] **Step 1: Add the class factory and exports**

Replace the contents of `windows/shell-ext/src/lib.rs` with:

```rust
//! `open_devcontainer` — Windows Explorer shell extension that adds a
//! conditional "Open in Devcontainer" command.

mod devcontainer;

#[cfg(windows)]
mod com;

#[cfg(windows)]
mod dll {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use windows::core::*;
    use windows::Win32::Foundation::*;
    use windows::Win32::System::Com::*;

    use crate::com::{OpenDevcontainerCommand, CLSID_OPEN_DEVCONTAINER};

    /// Outstanding object count; `DllCanUnloadNow` consults it.
    static LOCKS: AtomicUsize = AtomicUsize::new(0);

    #[implement(IClassFactory)]
    struct Factory;

    impl IClassFactory_Impl for Factory_Impl {
        fn CreateInstance(
            &self,
            outer: Ref<IUnknown>,
            iid: *const GUID,
            object: *mut *mut core::ffi::c_void,
        ) -> Result<()> {
            if !outer.is_null() {
                return Err(CLASS_E_NOAGGREGATION.into());
            }
            let command: IExplorerCommand = OpenDevcontainerCommand.into();
            unsafe { command.query(iid, object).ok() }
        }

        fn LockServer(&self, lock: BOOL) -> Result<()> {
            if lock.as_bool() {
                LOCKS.fetch_add(1, Ordering::SeqCst);
            } else {
                LOCKS.fetch_sub(1, Ordering::SeqCst);
            }
            Ok(())
        }
    }

    #[no_mangle]
    extern "system" fn DllGetClassObject(
        rclsid: *const GUID,
        riid: *const GUID,
        object: *mut *mut core::ffi::c_void,
    ) -> HRESULT {
        unsafe {
            if rclsid.is_null() || *rclsid != CLSID_OPEN_DEVCONTAINER {
                return CLASS_E_CLASSNOTAVAILABLE;
            }
            let factory: IClassFactory = Factory.into();
            factory.query(riid, object)
        }
    }

    #[no_mangle]
    extern "system" fn DllCanUnloadNow() -> HRESULT {
        if LOCKS.load(Ordering::SeqCst) == 0 {
            S_OK
        } else {
            S_FALSE
        }
    }

    // Bring the interface type into scope for `CreateInstance`.
    use windows::Win32::UI::Shell::IExplorerCommand;
}
```

- [x] **Step 2: Verify Linux build still passes**

Run: `cargo build --manifest-path windows/shell-ext/Cargo.toml && cargo test --manifest-path windows/shell-ext/Cargo.toml`
Expected: PASS (24 tests; `dll`/`com` skipped on Linux).

- [x] **Step 3: Commit**

```bash
git add windows/shell-ext/src/lib.rs
git commit -m "feat(windows): class factory + DllGetClassObject/DllCanUnloadNow exports"
```

---

## Task 9: Rewrite the Inno Setup installer

**Files:**
- Modify: `windows/installer.iss`

- [x] **Step 1: Replace the installer script**

Replace the entire contents of `windows/installer.iss` with:

```inno
[Setup]
AppName=Open in Devcontainer
AppVersion={#AppVersion}
AppPublisher=code-devcontainer
PrivilegesRequired=lowest
DefaultDirName={userappdata}\OpenInDevcontainer
DisableProgramGroupPage=yes
DisableDirPage=yes
OutputDir=Z:\dist
OutputBaseFilename=code-devcontainer-setup

[Files]
; The DLL is built on the Windows runner and staged next to this script.
Source: "open_devcontainer.dll"; DestDir: "{userappdata}\OpenInDevcontainer"; Flags: ignoreversion

[Registry]
; Register the COM server (in-process, apartment-threaded).
Root: HKCU; Subkey: "Software\Classes\CLSID\{{7B9E4C2A-1F3D-4E5A-8C6B-9D0E1F2A3B4C}"; ValueType: string; ValueName: ""; ValueData: "Open in Devcontainer"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\CLSID\{{7B9E4C2A-1F3D-4E5A-8C6B-9D0E1F2A3B4C}\InprocServer32"; ValueType: string; ValueName: ""; ValueData: "{userappdata}\OpenInDevcontainer\open_devcontainer.dll"
Root: HKCU; Subkey: "Software\Classes\CLSID\{{7B9E4C2A-1F3D-4E5A-8C6B-9D0E1F2A3B4C}\InprocServer32"; ValueType: string; ValueName: "ThreadingModel"; ValueData: "Apartment"

; Attach the command to folders and to the folder background.
Root: HKCU; Subkey: "Software\Classes\Directory\shell\OpenInDevcontainer"; ValueType: string; ValueName: "ExplorerCommandHandler"; ValueData: "{{7B9E4C2A-1F3D-4E5A-8C6B-9D0E1F2A3B4C}"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Directory\Background\shell\OpenInDevcontainer"; ValueType: string; ValueName: "ExplorerCommandHandler"; ValueData: "{{7B9E4C2A-1F3D-4E5A-8C6B-9D0E1F2A3B4C}"; Flags: uninsdeletekey

[UninstallDelete]
Type: filesandordirs; Name: "{userappdata}\OpenInDevcontainer"
```

> Note: in Inno Setup `{{` is an escaped literal `{`, so `{{7B9E...}` writes the
> literal GUID string `{7B9E4C2A-...}`.

- [x] **Step 2: Verify the script is consistent (visual review)**

Confirm: the CLSID in all four `Software\Classes\CLSID\...` and both
`ExplorerCommandHandler` values matches `7B9E4C2A-1F3D-4E5A-8C6B-9D0E1F2A3B4C`,
and the DLL filename matches `open_devcontainer.dll` (the `[lib] name` with
`lib` prefix dropped — windows-rs cdylib output is `open_devcontainer.dll`).

- [x] **Step 3: Commit**

```bash
git add windows/installer.iss
git commit -m "feat(windows): installer registers COM shell extension instead of PS1"
```

---

## Task 10: Update the justfile

**Files:**
- Modify: `justfile`

- [x] **Step 1: Replace the test recipes**

In `justfile`, replace this block:

```make
test: test-py test-windows

test-py:
    uv run pytest -rsx

test-py-fast:
    uv run pytest --no-cov -rsx

test-windows:
    pwsh -Command "Invoke-Pester windows/ -Output Detailed -PassThru | ForEach-Object { if (\$_.FailedCount -gt 0) { exit 1 } }"
```

with:

```make
test: test-py test-rust

test-py:
    uv run pytest -rsx

test-py-fast:
    uv run pytest --no-cov -rsx

test-rust:
    cargo test --manifest-path windows/shell-ext/Cargo.toml
```

- [x] **Step 2: Verify `just test-rust` runs**

Run: `just test-rust`
Expected: PASS (24 tests). If `just` is unavailable, run the underlying command:
`cargo test --manifest-path windows/shell-ext/Cargo.toml`.

- [x] **Step 3: Commit**

```bash
git add justfile
git commit -m "build: add test-rust, drop Pester test-windows"
```

---

## Task 11: Update CI workflow

**Files:**
- Modify: `.github/workflows/ci.yml`

- [x] **Step 1: Replace the `test-powershell` job with a Rust job**

In `.github/workflows/ci.yml`, replace this job:

```yaml
  test-powershell:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - name: Install Pester
        shell: pwsh
        run: Install-Module Pester -Force -Scope CurrentUser
      - name: Run Pester tests
        shell: pwsh
        run: |
          $result = Invoke-Pester windows/ -Output Detailed -PassThru
          exit $result.FailedCount
```

with:

```yaml
  test-rust:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
      - name: Unit tests (pure logic)
        run: cargo test --manifest-path windows/shell-ext/Cargo.toml

  build-windows-dll:
    runs-on: windows-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
        with:
          targets: x86_64-pc-windows-msvc
      - name: Build shell-ext DLL
        run: cargo build --release --target x86_64-pc-windows-msvc --manifest-path windows/shell-ext/Cargo.toml
```

> The `build-windows-dll` job proves the `#[cfg(windows)]` COM code compiles —
> this is where Task 7/Task 8 FFI-signature mismatches surface. Fix them until
> this job is green.

- [x] **Step 2: Validate YAML**

Run: `python3 -c "import yaml,sys; yaml.safe_load(open('.github/workflows/ci.yml')); print('ok')"`
Expected: `ok`.

- [x] **Step 3: Commit**

```bash
git add .github/workflows/ci.yml
git commit -m "ci: replace Pester job with Rust test + Windows DLL build"
```

---

## Task 12: Update Release workflow

**Files:**
- Modify: `.github/workflows/release.yml`

The installer build runs on `ubuntu-latest` via the `amake/innosetup` Docker
image, but the DLL must be built on Windows. Add a Windows job that builds and
uploads the DLL as an artifact, make the release job depend on it, download the
DLL into `windows/` before packaging, and drop the PS1 staging step.

- [x] **Step 1: Add a `build-dll` job and wire it into `release`**

In `.github/workflows/release.yml`, after the `permissions:` block and before
`jobs:`, the `jobs:` key stays. Add this new job as the **first** entry under
`jobs:` (above `release:`):

```yaml
  build-dll:
    runs-on: windows-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
        with:
          targets: x86_64-pc-windows-msvc
      - name: Build shell-ext DLL
        run: cargo build --release --target x86_64-pc-windows-msvc --manifest-path windows/shell-ext/Cargo.toml
      - uses: actions/upload-artifact@v4
        with:
          name: shell-ext-dll
          path: windows/shell-ext/target/x86_64-pc-windows-msvc/release/open_devcontainer.dll
```

- [x] **Step 2: Make `release` depend on `build-dll`**

Change the `release:` job header from:

```yaml
  release:
    runs-on: ubuntu-latest
    environment: pypi
    steps:
      - uses: actions/checkout@v4
        with:
          token: ${{ secrets.GITHUB_TOKEN }}
```

to:

```yaml
  release:
    runs-on: ubuntu-latest
    needs: build-dll
    environment: pypi
    steps:
      - uses: actions/checkout@v4
        with:
          token: ${{ secrets.GITHUB_TOKEN }}

      - name: Download shell-ext DLL
        uses: actions/download-artifact@v4
        with:
          name: shell-ext-dll
          path: windows
```

- [x] **Step 3: Drop the PS1 staging step**

Remove this step from the `release` job (the PS1 no longer exists):

```yaml
      - name: Stage PowerShell script
        run: cp windows/open-devcontainer.ps1 dist/
```

The "Build Windows installer" step is unchanged — `amake/innosetup` already
mounts `windows/` as `/work`, and `open_devcontainer.dll` now sits there next to
`installer.iss` (matching the installer's `Source: "open_devcontainer.dll"`).

- [x] **Step 4: Validate YAML**

Run: `python3 -c "import yaml; yaml.safe_load(open('.github/workflows/release.yml')); print('ok')"`
Expected: `ok`.

- [x] **Step 5: Commit**

```bash
git add .github/workflows/release.yml
git commit -m "ci: build shell-ext DLL on Windows and package it into the installer"
```

---

## Task 13: Remove the retired PowerShell files

**Files:**
- Delete: `windows/open-devcontainer.ps1`
- Delete: `windows/open-devcontainer.Tests.ps1`

- [x] **Step 1: Delete the files**

```bash
git rm windows/open-devcontainer.ps1 windows/open-devcontainer.Tests.ps1
```

- [x] **Step 2: Confirm nothing else references them**

Run: `grep -rn "open-devcontainer.ps1\|open-devcontainer.Tests" . --exclude-dir=.git --exclude-dir=target`
Expected: no matches (the installer, justfile, and workflow references were all updated in earlier tasks). If `README.md` still matches, that is fixed in Task 14.

- [x] **Step 3: Commit**

```bash
git commit -m "chore(windows): remove retired PowerShell context-menu scripts"
```

---

## Task 14: Update the README

**Files:**
- Modify: `README.md`

- [x] **Step 1: Collapse the Windows section to the single installer path**

In `README.md`, replace this block:

```markdown
## Windows — Explorer context menu

**Option 1 — Installer (recommended)**
Download `code-devcontainer-setup.exe` from the [latest GitHub release](../../releases/latest)
and run it. No admin rights required.

**Option 2 — PowerShell script**
Download `open-devcontainer.ps1` from the same release, then:

    .\open-devcontainer.ps1          # install context menu entry
    .\open-devcontainer.ps1 -Uninstall  # remove it

No admin rights required. The script adds an `HKCU` registry entry.
```

with:

```markdown
## Windows — Explorer context menu

Download `code-devcontainer-setup.exe` from the [latest GitHub release](../../releases/latest)
and run it. No admin rights required.

Right-click any folder (or the background of an open folder) that contains a
devcontainer config and choose **Open in Devcontainer**. The entry only appears
for folders that have a config. Uninstall from **Settings → Apps** ("Open in
Devcontainer").
```

- [x] **Step 2: Update the menu-visibility note near the top**

In `README.md`, the "Required folder structure" section currently says the entry
"shows for *any* folder". Replace:

```markdown
The **Open in Devcontainer** entry shows for *any* folder — selecting a single
directory, or right-clicking the background of an open folder. No special files
are needed for the menu item to appear.

For the folder to actually open as a working devcontainer, VS Code needs a
devcontainer config. Place it in either of these locations:
```

with:

```markdown
The **Open in Devcontainer** entry appears only for folders that contain a
devcontainer config — either by selecting a single directory or right-clicking
the background of an open folder. Place the config in either of these locations:
```

- [x] **Step 3: Verify no stale PS1 references remain**

Run: `grep -n "PowerShell\|open-devcontainer.ps1\|Option 1\|Option 2" README.md`
Expected: no matches.

- [x] **Step 4: Commit**

```bash
git add README.md
git commit -m "docs: collapse Windows install to single installer path"
```

---

## Task 15: Final verification

- [x] **Step 1: Full Rust test + Linux build**

Run: `cargo test --manifest-path windows/shell-ext/Cargo.toml`
Expected: PASS (24 tests).

- [x] **Step 2: Python suite still green**

Run: `uv run pytest -rsx`
Expected: PASS (unchanged from the Linux work).

- [x] **Step 3: Lint/format the repo**

Run: `uvx ruff check . && uvx ruff format --check .`
Expected: PASS. Also run `cargo fmt --manifest-path windows/shell-ext/Cargo.toml` and commit any formatting.

- [x] **Step 4: Confirm workflows parse and no stale references remain**

Run:
```bash
python3 -c "import yaml; [yaml.safe_load(open(f)) for f in ['.github/workflows/ci.yml','.github/workflows/release.yml']]; print('yaml ok')"
grep -rn "Pester\|open-devcontainer.ps1\|test-windows" . --exclude-dir=.git --exclude-dir=target
```
Expected: `yaml ok`, and no `grep` matches.

- [x] **Step 5: Manual smoke test on Windows (cannot be automated here)**

After CI produces `code-devcontainer-setup.exe`:
1. Install it (no admin).
2. Right-click a folder **with** a config → "Open in Devcontainer" appears and opens VS Code in the container.
3. Right-click a folder **without** a config → entry is absent.
4. Repeat 2–3 for the folder **background** (right-click empty space inside an open folder).
5. Uninstall → entry gone, DLL and keys removed.

---

## Self-Review notes

- **Spec coverage:** crate scaffold (T1); `has_config`/`strip_jsonc_comments`/`container_workspace`/`build_folder_uri` pure logic with tests mirroring the Python suite (T2–T5); `code` resolution + fallback + message box (T6); `IExplorerCommand` with `GetTitle`/`GetState`(ECS_HIDDEN)/`Invoke` (T7); class factory + `DllGetClassObject`/`DllCanUnloadNow` (T8); per-user `HKCU` CLSID + `ExplorerCommandHandler` registration, fixed GUID, uninstall cleanup (T9); `justfile` `test-rust` + remove `test-windows` (T10); CI Rust job + Windows DLL build, removed Pester (T11); Release Windows DLL build + packaging, `x86_64-pc-windows-msvc` only (T12); PS1 removal (T13); README collapse (T14). All spec items mapped.
- **Type consistency:** function names used identically across tasks (`has_config`, `container_workspace`, `build_folder_uri`, `resolve_code_command`, `open_in_devcontainer`, `CLSID_OPEN_DEVCONTAINER`). DLL output name `open_devcontainer.dll` is consistent between Cargo `[lib] name`, installer `Source`/`InprocServer32`, and the CI/release artifact path.
- **Known caveat (honest):** the COM code in Tasks 7–8 cannot be compiled on Linux and is version-sensitive to the `windows` crate. The plan flags this explicitly and routes verification through the Windows CI build (T11/T12) and the manual smoke test (T15). Treat the `build-windows-dll` CI job as the compile gate for that code.
```
