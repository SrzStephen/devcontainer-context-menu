# Conditional "Open in Devcontainer" context menu — design

**Date:** 2026-05-30

## Goal

The "Open in Devcontainer" context-menu entry should appear **only when the
target folder contains a devcontainer config**, on both Linux (Nautilus) and
Windows (Explorer).

A folder "has a config" when either of these exists:

1. `.devcontainer/devcontainer.json`
2. `devcontainer.json` (folder root)

## Linux (done)

The Nautilus extension already imports the shared core. A new
`has_devcontainer_config(folder: Path) -> bool` was added to
`src/code_devcontainer/devcontainer.py` (built on an extracted
`_config_candidates(folder)` helper, also used by `get_container_workspace`).

`code_devcontainer_nautilus.py` now returns an empty menu list from both
`get_file_items` and `get_background_items` unless `has_devcontainer_config` is
true for the target path. A `_uri_to_path` static helper converts the Nautilus
URI to a `Path` for both the visibility check and the open action.

Covered by pytest (`tests/test_devcontainer.py`): no config → False,
`.devcontainer/devcontainer.json` → True, root `devcontainer.json` → True.

## Windows (this design)

Static registry verbs (`HKCU\...\Directory\shell\...`) cannot be hidden based on
a child file's existence — `AppliesTo` only queries properties of the clicked
item, not its directory contents. True conditional visibility requires a COM
shell extension implementing `IExplorerCommand`, whose `GetState()` decides
visibility dynamically.

### Language / runtime

Rust with the `windows` crate. Produces a standalone `open_devcontainer.dll`
(`crate-type = ["cdylib"]`) with **no end-user runtime dependency** and none of
the CLR-in-Explorer hazards of a managed shell extension.

### Components — new crate `windows/shell-ext/`

- **`devcontainer.rs`** — platform-independent pure logic mirroring the Python
  core:
  - `has_config(folder: &Path) -> bool`
  - `strip_jsonc_comments(text: &str) -> String`
  - `container_workspace(folder: &Path) -> String` (reads `workspaceFolder`,
    else `/workspaces/<name>`)
  - `build_folder_uri(folder: &Path) -> String`
    (`vscode-remote://dev-container+<hex><workspace>`)

  Compiles on all platforms; unit-tested with `cargo test` (runs on Linux).

- **`com.rs`** — `#[cfg(windows)]` COM plumbing using the `windows` crate:
  - An `IExplorerCommand` implementation.
    - `GetTitle()` → `"Open in Devcontainer"`.
    - `GetState()` → `ECS_HIDDEN` unless `has_config(path)` is true.
    - `Invoke()` → `build_folder_uri` then launch
      `code --folder-uri <uri>`.
  - Class factory + `DllGetClassObject` / `DllCanUnloadNow` exports.
  - The clicked path comes from the `IShellItemArray` passed to the command
    (selected folder) or the background folder item.
  - No panics cross the COM boundary — failures return `HRESULT` errors.

### Registration (per-user, no admin)

The Inno Setup installer writes `HKCU` keys directly (no `regsvr32`):

- `HKCU\Software\Classes\CLSID\{GUID}\InprocServer32`
  → DLL path, `ThreadingModel = Apartment`
- `HKCU\Software\Classes\Directory\shell\OpenInDevcontainer`
  → `ExplorerCommandHandler = {GUID}`
- `HKCU\Software\Classes\Directory\Background\shell\OpenInDevcontainer`
  → `ExplorerCommandHandler = {GUID}`

A single fixed CLSID GUID is generated once and hard-coded in both the Rust
source and the installer script. Uninstall removes those keys and the DLL.

### Build, CI & bitness

- Target `x86_64-pc-windows-msvc` only (64-bit Explorer on 64-bit Windows). No
  32-bit DLL.
- The **Release** workflow gains a Windows-runner step:
  `rustup target add x86_64-pc-windows-msvc`, `cargo build --release`, then Inno
  Setup packages `open_devcontainer.dll` into `code-devcontainer-setup.exe`.
- **Unsigned**, matching the current PS1/installer. SmartScreen behaviour on the
  downloaded `.exe` is unchanged. Signing is out of scope.
- `justfile`: add `test-rust`
  (`cargo test --manifest-path windows/shell-ext/Cargo.toml`) and include it in
  `test`. Remove `test-windows` (Pester), since the PS1 is retired.

### Error handling

- `code` not on PATH → fall back to
  `C:\Program Files\Microsoft VS Code\bin\code.cmd`; if still missing, show a
  message box (parity with the retired PS1).
- Malformed/unreadable `devcontainer.json` → treated as "config present" for
  visibility, but `workspaceFolder` falls back to the default (matches Python).

### Testing

- **Pure logic:** Rust `#[cfg(test)]` unit tests mirroring the Python suite — no
  config → hidden; `.devcontainer/devcontainer.json` → shown; root
  `devcontainer.json` → shown; JSONC `workspaceFolder` parse; malformed-JSON
  fallback; URI hex format. Runnable in this container via `cargo test`.
- **COM / shell integration:** not verifiable on Linux. Confirmed by the CI
  Windows build compiling, plus a **manual smoke test on Windows**: install,
  then right-click a folder with a config (entry appears, opens VS Code) and one
  without (entry absent), for both a selected folder and the folder background.

### Removed

- `windows/open-devcontainer.ps1`
- `windows/open-devcontainer.Tests.ps1`
- README Windows section: collapse to the single installer path; drop the PS1
  option and the PS1-specific resolution note.

## Out of scope

- Code signing / SmartScreen reputation.
- 32-bit (`i686`) or ARM64 DLLs.
- Windows 11 "modern" menu styling beyond what `IExplorerCommand` provides
  automatically.
