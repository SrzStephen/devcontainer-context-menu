# Windows testing improvements — design

**Date:** 2026-07-15
**Component:** `windows/shell-ext` (Rust shell extension) and CI

## Problem

The Rust shell extension's pure, cross-platform logic (`devcontainer.rs`) is
well covered by unit tests that run on Linux. But everything behind
`#[cfg(windows)]` — the code where the real integration risk lives — has **zero
automated coverage**. It only compiles in CI, it never executes:

- `open_in_devcontainer`, `open_in_devcontainer_terminal` (the wt.exe-vs-cmd.exe
  branch selection and argv/escaping)
- `which_on_path`, `devcontainer_cli_available`
- The COM layer in `com.rs`: `GetState` / `Invoke`, `clicked_folder`,
  `copy_to_pwstr`
- The DLL exports and CLSID dispatch in `lib.rs`: `DllGetClassObject`, the class
  factory, `DllCanUnloadNow`

The well-tested code is exactly the code that is identical across platforms; the
Windows-specific glue that binds it to Explorer is untested.

## Decision: Windows runner, not Wine

Wine was considered (it can run cross-compiled `x86_64-pc-windows-gnu` test
binaries on Linux CI). Rejected as the primary mechanism:

- Its only real advantage is cost/speed (Linux minutes are cheaper; Windows
  runners carry a higher minute multiplier and slower boot).
- Its cost is fragility, and that fragility is worst at exactly the COM/shell
  layer we most want to verify — driving a real `IExplorerCommand` through a
  genuine `IShellItemArray` depends on Wine's partial `shell32` COM support.

A `windows-latest` runner provides real COM, `shell32`, registry, and PATH. The
project already runs `windows-latest` for `rust-lint` and `windows-build`, so it
is not new infrastructure. CI becomes the source of truth for the
`#[cfg(windows)]` surface; pure logic continues to be developed and tested on
Linux. **No local Windows machine is required.**

The one thing we engineer around: CI must never *actually* launch VS Code or
`wt.exe` (that spawns real GUI processes and verifies nothing). We handle this
with pure "plan" seams plus fake executables on PATH.

## Rust changes (production code)

Two small, parity-preserving refactors. They only relocate existing logic, so
parity with the Python core is preserved.

### Split "plan" from "spawn"

Extract the launch *decision* into pure functions, testable on Linux:

- `code_launch_plan(folder: &Path) -> Result<(String, Vec<String>), String>` —
  resolves the `code` launcher and builds `["--folder-uri", <uri>]`. Returns the
  same `Err` message as today when VS Code cannot be found.
- `terminal_launch_plan(wt_available: bool, folder: &Path) -> (String, Vec<String>)`
  — encodes the wt.exe-vs-cmd.exe branch, including the `escape_wt_semicolons`
  handling, and returns `(program, args)`.

`open_in_devcontainer` / `open_in_devcontainer_terminal` are reduced to:
*call the plan, then spawn*. The plans become unit-testable on any platform; the
thin spawn wrappers are covered by the Windows integration job.

### Leave the memoized CLI probe as-is

`devcontainer_cli_available` memoizes via `OnceLock` for process life, which pins
the first result process-wide. Rather than fight that:

- The terminal command's show/hide-by-CLI logic stays tested at the pure
  `terminal_state` level (already covered).
- The Windows integration job tests the terminal command's Invoke/argv, not the
  cached availability probe.

No change to this function.

## New integration tests (`#[cfg(windows)]`, run on the runner)

Drive the **real** `IExplorerCommand` contract against temp folders.

- **`GetState`** — build a genuine `IShellItemArray`
  (`SHCreateItemFromParsingName` → `SHCreateShellItemArrayFromShellItem`) for:
  - a plain temp folder → expect `ECS_HIDDEN`
  - a temp folder containing `.devcontainer/devcontainer.json` → expect
    `ECS_ENABLED`
- **`Invoke`** — prepend a temp dir containing a fake `code.cmd` (which echoes
  `%*` to a sentinel file) to `PATH`; invoke the open command; poll for the
  sentinel and assert the captured argv contains `--folder-uri` and the expected
  `vscode-remote://dev-container+…` URI. Exercises the real `which_on_path` +
  `Command::spawn` path end-to-end.
- **DLL layer** —
  - `DllGetClassObject` returns a factory for both known CLSIDs and
    `CLASS_E_CLASSNOTAVAILABLE` for an unknown one.
  - `CreateInstance` yields an `IExplorerCommand` whose `GetTitle` distinguishes
    the open command from the terminal command.
  - `DllCanUnloadNow` reflects `LockServer` add/release.

### Concurrency

Tests that mutate `PATH` (the fake-`code.cmd` injection) affect the whole
process and would race under Cargo's parallel test runner. They run serially
behind a `static Mutex` — no new dependency.

## CI changes

| Job | Runner | Change |
|---|---|---|
| `rust-lint` | windows | unchanged |
| `windows-test` → `rust-test-linux` | ubuntu | `cargo test`; now also covers the new pure `*_launch_plan` seams |
| **`rust-test-windows`** (new) | windows | `cargo test`; runs the `#[cfg(windows)]` unit + integration tests (the real contract) |
| `windows-build` | windows | unchanged (still produces the cdylib for the installer) |

Net effect: **one new Windows job**, no Wine, no local-Windows dependency.

## Sequencing

The repo follows TDD. For each integration test, write it red first, then
perform the plan/spawn refactor, keeping the existing pure-logic tests green
throughout.

## Out of scope

- Wine-based test execution.
- Changes to the Python / Nautilus side of the project.
- Testing actual VS Code / Windows Terminal launch behavior (we assert the
  argv/branch decision and that the resolved executable is spawned, via fakes —
  not the downstream application).
