# Windows Testing Improvements Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give the Rust shell extension's Windows-specific glue (spawning, COM `IExplorerCommand`, DLL exports) real automated coverage via testable pure seams plus a `windows-latest` CI job.

**Architecture:** Two parity-preserving refactors extract the launch *decisions* (`code_launch_plan`, `terminal_launch_plan`) into pure, cross-platform functions unit-tested on Linux. New `#[cfg(all(test, windows))]` tests drive the real COM contract (`GetState` via a genuine `IShellItemArray`, DLL `DllGetClassObject`/CLSID dispatch/`DllCanUnloadNow`) and the real spawn path (`open_in_devcontainer` resolving a fake `code.cmd` on `PATH`). A new `rust-test-windows` CI job runs these on a real Windows runner; Wine is not used.

**Tech Stack:** Rust, `windows` crate 0.58 (COM/`shell32`), `serde_json`, GitHub Actions (`ubuntu-latest` + `windows-latest`).

## Global Constraints

- Rust edition 2021; crate `open-devcontainer`, lib name `open_devcontainer`, `crate-type = ["cdylib"]`.
- `windows` crate `0.58`; already-enabled features: `implement`, `Win32_Foundation`, `Win32_System_Com`, `Win32_UI_Shell`, `Win32_UI_WindowsAndMessaging`. Do not add new dependencies.
- Refactors must preserve behavior parity with the Python core (`src/code_devcontainer/devcontainer.py`) — only relocate existing logic.
- No local Windows machine is assumed; Windows-only tests are validated by the CI `rust-test-windows` job. Linux tests run via `cargo test --manifest-path windows/shell-ext/Cargo.toml`.
- All manifest-scoped cargo commands use `--manifest-path windows/shell-ext/Cargo.toml`.
- CI must never actually launch VS Code or Windows Terminal; use pure seams and a fake `code.cmd` that records its argv.

---

## File Structure

- `windows/shell-ext/src/devcontainer.rs` — add pure `code_launch_plan` / `terminal_launch_plan`; slim `open_in_devcontainer` / `open_in_devcontainer_terminal` to *plan → spawn*; add Linux seam tests to the existing `#[cfg(test)] mod tests`; add a new `#[cfg(all(test, windows))] mod win_tests` for the real spawn test.
- `windows/shell-ext/src/com.rs` — add a `#[cfg(all(test, windows))] mod win_tests` driving `IExplorerCommand::GetState` through a real `IShellItemArray`.
- `windows/shell-ext/src/lib.rs` — inside `mod dll`, add a `#[cfg(all(test, windows))] mod tests` for `DllGetClassObject`, per-CLSID `CreateInstance`/`GetTitle`, and `DllCanUnloadNow`/`LockServer`.
- `.github/workflows/ci.yml` — rename `windows-test` → `rust-test-linux`; add a `rust-test-windows` job on `windows-latest`.

---

### Task 1: Pure `code_launch_plan` seam + refactor `open_in_devcontainer`

**Files:**
- Modify: `windows/shell-ext/src/devcontainer.rs:234-252` (the `open_in_devcontainer` block) and add `code_launch_plan` just above it.
- Test: `windows/shell-ext/src/devcontainer.rs` — existing `#[cfg(test)] mod tests` (runs on Linux).

**Interfaces:**
- Consumes: existing `resolve_code_command`, `build_folder_uri`, `CODE_FALLBACK`.
- Produces: `pub fn code_launch_plan(folder: &Path, which: impl Fn(&str) -> Option<String>, exists: impl Fn(&str) -> bool) -> Result<(String, Vec<String>), String>` — returns `(program, args)` where `args == ["--folder-uri", <uri>]`; `Err("VS Code not found. Install VS Code and ensure 'code' is in PATH.")` when unresolved.

- [ ] **Step 1: Write the failing tests**

Add to the existing `#[cfg(test)] mod tests` in `devcontainer.rs`:

```rust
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
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path windows/shell-ext/Cargo.toml code_launch_plan`
Expected: FAIL — `cannot find function code_launch_plan in this scope`.

- [ ] **Step 3: Add `code_launch_plan` and refactor `open_in_devcontainer`**

Insert this function immediately above the `#[cfg(windows)] pub fn open_in_devcontainer` definition (around line 234):

```rust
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
```

Replace the body of `open_in_devcontainer` (lines 238-252) so it delegates to the plan:

```rust
#[cfg(windows)]
pub fn open_in_devcontainer(folder: &Path) -> Result<(), String> {
    use std::process::Command;

    let (program, args) =
        code_launch_plan(folder, |name| which_on_path(name), |p| Path::new(p).exists())?;
    Command::new(program)
        .args(&args)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Failed to launch VS Code: {e}"))
}
```

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path windows/shell-ext/Cargo.toml`
Expected: PASS — all existing tests plus the two new ones.

- [ ] **Step 5: Commit**

```bash
git add windows/shell-ext/src/devcontainer.rs
git commit -m "refactor: extract pure code_launch_plan seam for testability"
```

---

### Task 2: Pure `terminal_launch_plan` seam + refactor `open_in_devcontainer_terminal`

**Files:**
- Modify: `windows/shell-ext/src/devcontainer.rs:202-232` (the `open_in_devcontainer_terminal` block); add `terminal_launch_plan` just above it; remove the now-unnecessary `#[cfg_attr(not(windows), allow(dead_code))]` on `escape_wt_semicolons` (line 179).
- Test: `windows/shell-ext/src/devcontainer.rs` — existing `#[cfg(test)] mod tests`.

**Interfaces:**
- Consumes: existing `build_terminal_shell_command`, `escape_wt_semicolons`.
- Produces: `pub fn terminal_launch_plan(wt_available: bool, folder: &Path) -> (String, Vec<String>)` — returns `("wt.exe", ["sh", "-c", <escaped>])` when `wt_available`, else `("cmd.exe", ["/c", "sh", "-c", <raw>])`.

- [ ] **Step 1: Write the failing tests**

Add to the existing `#[cfg(test)] mod tests` in `devcontainer.rs`:

```rust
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
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path windows/shell-ext/Cargo.toml terminal_launch_plan`
Expected: FAIL — `cannot find function terminal_launch_plan in this scope`.

- [ ] **Step 3: Add `terminal_launch_plan`, refactor the spawn wrapper, drop the stale attribute**

Change line 179 from:

```rust
#[cfg_attr(not(windows), allow(dead_code))]
fn escape_wt_semicolons(cmd: &str) -> String {
```

to (the function is now called by the cross-platform `terminal_launch_plan`, so it is no longer dead on non-Windows):

```rust
fn escape_wt_semicolons(cmd: &str) -> String {
```

Insert this function immediately above `#[cfg(windows)] pub fn open_in_devcontainer_terminal` (around line 202):

```rust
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
```

Replace the body of `open_in_devcontainer_terminal` (lines 212-232) with:

```rust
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
```

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path windows/shell-ext/Cargo.toml`
Expected: PASS — all existing tests plus the two new ones.

- [ ] **Step 5: Commit**

```bash
git add windows/shell-ext/src/devcontainer.rs
git commit -m "refactor: extract pure terminal_launch_plan seam for testability"
```

---

### Task 3: Windows integration — `GetState` via a real `IShellItemArray`

These are characterization tests of existing behavior; against current `com.rs` they are expected to PASS (on the Windows runner). They lock in the show/hide contract. They compile only under `cfg(windows)`.

**Files:**
- Modify: `windows/shell-ext/src/com.rs` — append a `#[cfg(all(test, windows))] mod win_tests` at end of file.

**Interfaces:**
- Consumes: `DevcontainerCommand::open()`, the `IExplorerCommand` it converts into, `devcontainer::has_config`, and (already imported in `com.rs`) `SHCreateItemFromParsingName`, `SHCreateShellItemArrayFromShellItem`, `IShellItem`, `IShellItemArray`, `ECS_ENABLED`, `ECS_HIDDEN`, `PCWSTR`, `BOOL`.
- Produces: nothing consumed by later tasks.

- [ ] **Step 1: Write the tests**

Append to `windows/shell-ext/src/com.rs`:

```rust
#[cfg(all(test, windows))]
mod win_tests {
    use super::*;
    use std::os::windows::ffi::OsStrExt;
    use std::path::PathBuf;
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};

    /// Minimal unique temp dir; removed on drop.
    struct Tmp(PathBuf);
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn tmpdir() -> Tmp {
        let mut p = std::env::temp_dir();
        p.push(format!(
            "odc-com-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&p).unwrap();
        Tmp(p)
    }

    fn shell_array_for(path: &Path) -> IShellItemArray {
        let wide: Vec<u16> = path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        unsafe {
            let item: IShellItem =
                SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None).unwrap();
            SHCreateShellItemArrayFromShellItem(&item).unwrap()
        }
    }

    fn state_for(path: &Path) -> u32 {
        let cmd: IExplorerCommand = DevcontainerCommand::open().into();
        let array = shell_array_for(path);
        unsafe { cmd.GetState(&array, BOOL(0)).unwrap() }
    }

    #[test]
    fn getstate_hidden_for_plain_folder() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        let dir = tmpdir();
        assert_eq!(state_for(&dir.0), ECS_HIDDEN.0 as u32);
    }

    #[test]
    fn getstate_enabled_for_devcontainer_folder() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        let dir = tmpdir();
        let dc = dir.0.join(".devcontainer");
        std::fs::create_dir(&dc).unwrap();
        std::fs::write(dc.join("devcontainer.json"), "{}").unwrap();
        assert_eq!(state_for(&dir.0), ECS_ENABLED.0 as u32);
    }
}
```

- [ ] **Step 2: Compile-check the Windows target locally (best effort)**

Run: `cargo test --manifest-path windows/shell-ext/Cargo.toml --target x86_64-pc-windows-gnu --no-run`
Expected: builds if the `x86_64-pc-windows-gnu` target + `mingw-w64` are installed. If the target is unavailable in this environment, skip this step — the `rust-test-windows` CI job (Task 6) is the authoritative check.

- [ ] **Step 3: Commit**

```bash
git add windows/shell-ext/src/com.rs
git commit -m "test: drive GetState show/hide via real IShellItemArray on windows"
```

- [ ] **Step 4: Verify on CI after Task 6 lands**

The `rust-test-windows` job runs these; expected result PASS (characterizes the current show/hide contract).

---

### Task 4: Windows integration — real spawn path via a fake `code.cmd`

Verifies `open_in_devcontainer` (as refactored in Task 1) resolves a launcher via the *real* `which_on_path` and spawns it with the `--folder-uri` argv. Rust's `std::process::Command` runs `.cmd` files through `cmd.exe`, so the fake batch executes and records its argv. Expected PASS on the Windows runner.

**Files:**
- Modify: `windows/shell-ext/src/devcontainer.rs` — append a `#[cfg(all(test, windows))] mod win_tests` at end of file (after the existing `#[cfg(test)] mod tests`).

**Interfaces:**
- Consumes: `open_in_devcontainer`, `build_folder_uri`.
- Produces: nothing consumed by later tasks.

- [ ] **Step 1: Write the test**

Append to `windows/shell-ext/src/devcontainer.rs`:

```rust
#[cfg(all(test, windows))]
mod win_tests {
    use super::*;
    use std::sync::Mutex;

    /// Serializes tests that mutate the process-global PATH.
    static PATH_GUARD: Mutex<()> = Mutex::new(());

    fn tmpdir() -> PathBuf {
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
        p
    }

    #[test]
    fn open_spawns_resolved_code_with_folder_uri() {
        let _guard = PATH_GUARD.lock().unwrap();

        // A fake `code.cmd` on PATH that records its argv to a sentinel file.
        let bindir = tmpdir();
        let sentinel = bindir.join("args.txt");
        let batch = format!("@echo %* > \"{}\"\r\n", sentinel.display());
        std::fs::write(bindir.join("code.cmd"), batch).unwrap();

        let folder = tmpdir();

        let saved = std::env::var_os("PATH").unwrap_or_default();
        let new_path = format!("{};{}", bindir.display(), saved.to_string_lossy());
        std::env::set_var("PATH", &new_path);

        open_in_devcontainer(&folder).unwrap();

        // Spawn is async; poll for the sentinel (up to ~5s).
        let mut contents = String::new();
        for _ in 0..50 {
            if let Ok(s) = std::fs::read_to_string(&sentinel) {
                if !s.trim().is_empty() {
                    contents = s;
                    break;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        std::env::set_var("PATH", saved);
        let _ = std::fs::remove_dir_all(&bindir);
        let _ = std::fs::remove_dir_all(&folder);

        assert!(contents.contains("--folder-uri"), "argv was: {contents}");
        assert!(
            contents.contains("vscode-remote://dev-container+"),
            "argv was: {contents}"
        );
    }
}
```

- [ ] **Step 2: Compile-check the Windows target locally (best effort)**

Run: `cargo test --manifest-path windows/shell-ext/Cargo.toml --target x86_64-pc-windows-gnu --no-run`
Expected: builds if the gnu target + `mingw-w64` are present; otherwise skip — CI is authoritative.

- [ ] **Step 3: Commit**

```bash
git add windows/shell-ext/src/devcontainer.rs
git commit -m "test: verify open_in_devcontainer spawns resolved launcher with folder-uri"
```

- [ ] **Step 4: Verify on CI after Task 6 lands**

`rust-test-windows` runs it; expected PASS.

---

### Task 5: Windows integration — DLL dispatch, per-CLSID title, unload

Characterization tests of the existing DLL exports. They live inside `mod dll` so they can call its private `DllGetClassObject` / `DllCanUnloadNow`. Expected PASS on the Windows runner.

**Files:**
- Modify: `windows/shell-ext/src/lib.rs` — inside `mod dll`, append a `#[cfg(all(test, windows))] mod tests` (place it before the closing brace of `mod dll`, after the `use windows::Win32::UI::Shell::IExplorerCommand;` line).

**Interfaces:**
- Consumes (all in-scope within `mod dll`): `DllGetClassObject`, `DllCanUnloadNow`, `CLSID_OPEN_DEVCONTAINER`, `CLSID_OPEN_DEVCONTAINER_TERMINAL`, `IClassFactory`, `IExplorerCommand`, `GUID`, `S_OK`, `S_FALSE`, `CLASS_E_CLASSNOTAVAILABLE`, `BOOL`.
- Produces: nothing consumed by later tasks.

- [ ] **Step 1: Write the tests**

Inside `mod dll` in `lib.rs`, immediately before its closing `}`, add:

```rust
    #[cfg(all(test, windows))]
    mod tests {
        use super::*;
        use core::ffi::c_void;
        use core::ptr::null_mut;
        use windows::core::Interface;

        /// Obtain the class factory for a CLSID via the raw export.
        fn factory_for(clsid: &GUID) -> IClassFactory {
            let mut obj: *mut c_void = null_mut();
            let hr = DllGetClassObject(clsid, &IClassFactory::IID, &mut obj);
            assert!(hr.is_ok(), "DllGetClassObject failed: {hr:?}");
            unsafe { IClassFactory::from_raw(obj) }
        }

        /// The command title produced by a CLSID's factory.
        fn title_for(clsid: &GUID) -> String {
            let factory = factory_for(clsid);
            let cmd: IExplorerCommand = unsafe { factory.CreateInstance(None).unwrap() };
            let pw = unsafe { cmd.GetTitle(None).unwrap() };
            unsafe { pw.to_string().unwrap() }
        }

        #[test]
        fn dispatch_open_clsid_yields_open_title() {
            assert_eq!(title_for(&CLSID_OPEN_DEVCONTAINER), "Open in Devcontainer");
        }

        #[test]
        fn dispatch_terminal_clsid_yields_terminal_title() {
            assert_eq!(
                title_for(&CLSID_OPEN_DEVCONTAINER_TERMINAL),
                "Open in Devcontainer Terminal"
            );
        }

        #[test]
        fn unknown_clsid_is_class_not_available() {
            let other = GUID::from_u128(0x00000000_0000_0000_0000_000000000001);
            let mut obj: *mut c_void = null_mut();
            let hr = DllGetClassObject(&other, &IClassFactory::IID, &mut obj);
            assert_eq!(hr, CLASS_E_CLASSNOTAVAILABLE);
        }

        #[test]
        fn can_unload_tracks_lock_server() {
            // NOTE: LOCKS is process-global; this is the only test that touches it.
            assert_eq!(DllCanUnloadNow(), S_OK);
            let factory = factory_for(&CLSID_OPEN_DEVCONTAINER);
            unsafe { factory.LockServer(BOOL(1)).unwrap() };
            assert_eq!(DllCanUnloadNow(), S_FALSE);
            unsafe { factory.LockServer(BOOL(0)).unwrap() };
            assert_eq!(DllCanUnloadNow(), S_OK);
        }
    }
```

- [ ] **Step 2: Compile-check the Windows target locally (best effort)**

Run: `cargo test --manifest-path windows/shell-ext/Cargo.toml --target x86_64-pc-windows-gnu --no-run`
Expected: builds if the gnu target + `mingw-w64` are present; otherwise skip — CI is authoritative.

- [ ] **Step 3: Commit**

```bash
git add windows/shell-ext/src/lib.rs
git commit -m "test: verify DLL CLSID dispatch, titles, and unload accounting"
```

- [ ] **Step 4: Verify on CI after Task 6 lands**

`rust-test-windows` runs it; expected PASS.

---

### Task 6: CI — rename Linux job, add `rust-test-windows`

**Files:**
- Modify: `.github/workflows/ci.yml:55-61` (the `windows-test` job).

**Interfaces:**
- Consumes: the tests added in Tasks 1–5.
- Produces: two jobs — `rust-test-linux` (ubuntu) and `rust-test-windows` (windows).

- [ ] **Step 1: Rename the Linux job and add the Windows job**

Replace the existing `windows-test` job (currently lines 55-61):

```yaml
  windows-test:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
      - name: Unit tests (pure logic)
        run: cargo test --manifest-path windows/shell-ext/Cargo.toml
```

with:

```yaml
  rust-test-linux:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
      - name: Unit tests (pure logic + launch-plan seams)
        run: cargo test --manifest-path windows/shell-ext/Cargo.toml

  rust-test-windows:
    runs-on: windows-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
        with:
          targets: x86_64-pc-windows-msvc
      - name: Integration tests (COM contract, DLL dispatch, spawn path)
        run: cargo test --manifest-path windows/shell-ext/Cargo.toml --target x86_64-pc-windows-msvc
```

- [ ] **Step 2: Validate the workflow YAML**

Run: `python -c "import yaml,sys; yaml.safe_load(open('.github/workflows/ci.yml')); print('ok')"`
Expected: prints `ok`.

- [ ] **Step 3: Commit and push to trigger CI**

```bash
git add .github/workflows/ci.yml
git commit -m "ci: run rust tests on windows runner; rename linux job"
git push
```

- [ ] **Step 4: Confirm CI is green**

Check the Actions run for this branch: `rust-test-linux`, `rust-test-windows`, `rust-lint`, and `windows-build` all pass. The Windows integration tests (Tasks 3–5) run for the first time here — expected PASS. If `rust-test-windows` fails to compile on a `windows` crate signature mismatch (e.g. `GetState`'s return type or a `BOOL`/`bool` param), adjust the call site to match the 0.58 signature reported by the compiler, then re-push.

---

## Self-Review

**Spec coverage:**
- "Split plan from spawn" → Tasks 1 (`code_launch_plan`) and 2 (`terminal_launch_plan`). ✓
- "Leave memoized CLI probe as-is" → honored; no task modifies `devcontainer_cli_available`; terminal show/hide-by-CLI stays covered by the existing `terminal_state` tests. ✓
- `GetState` show/hide via real `IShellItemArray` → Task 3. ✓
- `Invoke`/spawn via fake `code.cmd` on PATH asserting `--folder-uri` → Task 4. ✓
- DLL layer (`DllGetClassObject` both CLSIDs + unknown → `CLASS_E_CLASSNOTAVAILABLE`, per-CLSID `GetTitle`, `DllCanUnloadNow`/`LockServer`) → Task 5. ✓
- Concurrency via `static Mutex`, no new dependency → Task 4 `PATH_GUARD`; Task 5 notes LOCKS is single-test. ✓
- CI: rename `windows-test` → `rust-test-linux`, add `rust-test-windows`, keep `windows-build` → Task 6. ✓
- No Wine → confirmed; only a best-effort local gnu compile-check, CI uses msvc. ✓

**Placeholder scan:** No TBD/TODO; every code step shows full code; the one hedge (Task 6 Step 4 signature note) is a concrete fallback instruction, not a placeholder.

**Type consistency:** `code_launch_plan` and `terminal_launch_plan` return `(String, Vec<String>)`; both refactored spawn wrappers destructure `(program, args)` identically. `GetState` compared against `ECS_HIDDEN.0 as u32` / `ECS_ENABLED.0 as u32` consistent with the impl returning `Ok(ECS_*.0 as u32)`. `factory_for`/`title_for` signatures match their call sites.
