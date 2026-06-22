# Open in Devcontainer Terminal — Design

Date: 2026-06-21

## Overview

Add a second action, parallel to the existing **Open in Devcontainer**, that drops
the user into a **shell inside the running devcontainer** using the official
`devcontainer` CLI. It appears on the same three surfaces (CLI, Nautilus, Windows
Explorer) and under the same visibility condition (the folder contains a
devcontainer config), but instead of launching the VS Code GUI it ensures the
container is running and opens an interactive shell in it.

The container is started (if needed) and a shell is launched with:

```sh
devcontainer up --workspace-folder <path>
devcontainer exec --workspace-folder <path> \
    /bin/sh -c 'command -v bash >/dev/null 2>&1 && exec bash -l || exec sh -l'
```

`devcontainer up` is idempotent: it builds/starts the container on a cold start and
returns quickly when it is already running. The shell prefers `bash` (login shell)
and falls back to `sh` when bash is unavailable in the image.

## Approach

The project already maintains a cross-platform core in two mirrored modules:
`src/devcontainer_context_menu/devcontainer.py` (Python) and
`windows/shell-ext/src/devcontainer.rs` (Rust). The terminal feature follows the
same split:

- **Shared core** gains small helpers for resolving the `devcontainer` CLI and
  building the shell command string.
- **Surface-specific code** owns *how* the command runs: inline in the current
  terminal for the CLI, or by spawning a terminal emulator for the context menus.

The rejected alternative — fully separate launch logic per surface — would drift
out of parity over time, which is exactly what the mirrored-core structure exists
to prevent.

## Core additions

### Python (`src/devcontainer_context_menu/devcontainer.py`)

- `resolve_devcontainer_cli() -> str` — returns the path to the `devcontainer`
  executable via `shutil.which("devcontainer")`, raising `FileNotFoundError` with a
  clear install hint when it is absent (mirrors the existing `open_devcontainer`
  handling of a missing `code`).
- `has_devcontainer_cli() -> bool` — non-raising predicate
  (`shutil.which("devcontainer") is not None`) used by the Nautilus visibility check
  so the menu item can be hidden when the CLI is unavailable.
- `build_terminal_shell_command(folder: Path) -> str` — returns the single-line
  shell command used when a terminal emulator is spawned. It chains
  `devcontainer up && devcontainer exec … <shell>` and appends a
  `|| { echo "<install/start hint>"; read … }` tail so that a failed start keeps the
  spawned window open long enough for the user to read the error.
- `open_devcontainer_terminal(folder: Path) -> None` — the **inline** path for the
  CLI. Resolves the CLI, runs `devcontainer up` then `devcontainer exec …` with
  inherited stdio (the user is already in a terminal). Raises on a missing CLI; the
  CLI entrypoint surfaces the message.

The shell-selection snippet (`command -v bash … exec bash -l || exec sh -l`) lives
in one place and is reused by both `build_terminal_shell_command` and
`open_devcontainer_terminal`.

### Rust (`windows/shell-ext/src/devcontainer.rs`)

Mirrors of the above:

- `resolve_devcontainer_command(which, exists)` — injected-lookup resolver in the
  style of the existing `resolve_code_command`, so it is unit-testable without a
  real PATH. Returns `None` when the CLI is absent, which the `GetState` visibility
  check uses to hide the terminal command.
- `devcontainer_cli_available() -> bool` — a **cached** presence check for the hot
  `GetState` path. The first call runs the real PATH lookup; the result is stored in
  a `OnceLock<bool>` (process-global) so every subsequent right-click is free.
  Whether `devcontainer` is on `PATH` does not vary per folder and rarely changes
  while `explorer.exe` keeps the DLL loaded, so a once-cache is acceptable; the cost
  is that installing the CLI mid-session requires an Explorer restart before the
  item appears. (A short-TTL re-probe is a documented future option if that becomes
  a problem — out of scope here.)
- `which_on_path` is updated to probe `.cmd`/`.exe` **before** the bare name (and
  `.bat`), since `@devcontainers/cli` installs as `devcontainer.cmd` on Windows;
  this saves a stat per `PATH` directory on the success path. `resolve_code_command`
  shares the helper and benefits from the same ordering.
- `build_terminal_shell_command(folder) -> String` — the same `up && exec …` shell
  string the Linux side builds.
- A Windows-only spawn that launches the terminal (see Windows surface).

## CLI surface

Add a **separate console-script entrypoint**, `code-devcontainer-terminal`, parallel
to the existing `code-devcontainer`:

```sh
code-devcontainer-terminal [path]   # open a shell in the container
code-devcontainer [path]            # unchanged: open the VS Code GUI
```

Implementation in `cli.py`: a second Typer app (e.g. `terminal_app`) with its own
command that performs the same directory validation as the existing command (must
exist and be a directory) and then calls `open_devcontainer_terminal(folder)`. The
existing `app`/`code-devcontainer` command is untouched, so today's behavior is
fully backward compatible.

`pyproject.toml` `[project.scripts]` gains:

```toml
code-devcontainer = "devcontainer_context_menu.cli:app"
code-devcontainer-terminal = "devcontainer_context_menu.cli:terminal_app"
```

The shared validation logic is factored into a small helper so both entrypoints
resolve and check the folder identically.

## Nautilus surface (Linux)

Add a second menu item, **"Open in Devcontainer Terminal"**, to both
`get_file_items` and `get_background_items`. Unlike the existing item (gated on
`has_devcontainer_config` alone), this item is shown only when **both**
`has_devcontainer_config` **and** `has_devcontainer_cli()` are true. When the
folder has a config but the `devcontainer` CLI is not on `PATH`, the terminal item
is omitted while the existing **Open in Devcontainer** item still appears.

Its activation handler (reached only when the CLI is known to be present):

1. Resolves a terminal emulator: try `x-terminal-emulator` first (Debian's
   configured default), then a probe list in order: `gnome-terminal`, `konsole`,
   `xfce4-terminal`, `xterm`.
2. Spawns the terminal running the shell command:
   `term <exec-flag> sh -c '<build_terminal_shell_command>'`, where the exec flag is
   `--` for `gnome-terminal` and `-e` for the others (including
   `x-terminal-emulator`).

If no terminal emulator can be found at all, the handler does nothing (there is no
console to report to); this is an accepted edge case for a desktop with no terminal
installed.

## Windows surface (Explorer)

- Add a second `IExplorerCommand` implementation, `OpenDevcontainerTerminalCommand`,
  with its own **new CLSID** (distinct from `CLSID_OPEN_DEVCONTAINER`) and title
  "Open in Devcontainer Terminal". Its `GetState` returns `ECS_ENABLED` only when
  **both** `has_config` **and** the `devcontainer` CLI is available; otherwise
  `ECS_HIDDEN`. So a missing CLI hides the item entirely, the same as on Nautilus —
  there is no pre-check `MessageBox` and no error dialog for the terminal command.
- **Latency:** `GetState` runs on every right-click, so the two checks are ordered
  cheapest-first and short-circuit: evaluate `has_config` (1–2 stats, per-folder)
  first, and only then `devcontainer_cli_available()`. Rust `&&` laziness means an
  ordinary (non-devcontainer) folder never touches `PATH`. When config *is* present,
  the CLI check is served from the `OnceLock` cache after its first call, so the
  unbounded `PATH` walk happens at most once per Explorer session rather than per
  right-click. The gate decision is a small pure helper —
  `terminal_state(has_config: bool, cli_available: impl Fn() -> bool) -> bool` —
  that takes the CLI check as a lazy closure, so the short-circuit (closure not
  called when `has_config` is false) is unit-testable without a real `PATH`.
  `GetState` calls it with the real cached probe:

  ```rust
  let enabled = devcontainer::terminal_state(
      devcontainer::has_config(&path),
      devcontainer::devcontainer_cli_available,
  );
  ```
- Refactor the COM glue (`lib.rs`) so the class factory and `DllGetClassObject`
  dispatch on the requested CLSID and return the matching command. Today both are
  hardcoded to the single open command; they must recognize both CLSIDs.
- `Invoke` spawns the **default shell via Windows Terminal**: launch `wt.exe` (with
  no profile argument, so it uses the configured default profile/shell) running the
  shell command. If `wt.exe` is not present, fall back to `cmd.exe`. Because the CLI
  presence is already enforced in `GetState`, `Invoke` does not re-check it.
- `installer.iss` gains: the new CLSID registration (`InprocServer32` pointing at
  the same DLL, `ThreadingModel = Apartment`) and `Directory\shell` +
  `Directory\Background\shell` `ExplorerCommandHandler` entries for the terminal
  command, all with `uninsdeletekey`.

Missing-CLI handling is now uniform across desktops: both Nautilus and Windows hide
the terminal item when the `devcontainer` CLI is not on `PATH`, so neither surface
shows a runtime "CLI not found" message for this command.

## Error handling summary

| Condition | CLI | Nautilus | Windows |
|---|---|---|---|
| `devcontainer` CLI missing | raise → message on stderr, exit non-zero | menu item hidden (gated on CLI presence) | menu item hidden (`GetState` → `ECS_HIDDEN`) |
| Container fails to start | inherited stdio shows error | terminal stays open (error-tail keeps it up) | terminal stays open (error-tail keeps it up) |
| No terminal emulator found | n/a (already in a terminal) | handler is a no-op | `wt.exe` default shell, falls back to `cmd.exe` |

## Testing

- **Python**
  - CLI dispatch: the `code-devcontainer-terminal` entrypoint calls
    `open_devcontainer_terminal`; the existing `code-devcontainer` entrypoint still
    calls `open_devcontainer`; directory validation applies to both.
  - `build_terminal_shell_command` contains the `up`, `exec`, workspace-folder
    path, and the bash→sh selection.
  - `resolve_devcontainer_cli` raises with a helpful message when `which` returns
    `None` (mocked); `has_devcontainer_cli()` returns `True`/`False` matching
    `which`.
  - Nautilus visibility: the terminal item appears only when both
    `has_devcontainer_config` and `has_devcontainer_cli()` are true, and is omitted
    when the CLI is missing even though the config exists.
  - Terminal-emulator resolution: mock `shutil.which` to assert the
    `x-terminal-emulator`-first ordering and the per-terminal exec flag.
- **Rust**
  - `resolve_devcontainer_command` prefers a PATH hit and returns `None` when
    missing (injected lookups, mirroring `resolve_code_command` tests).
  - `which_on_path` resolves a `devcontainer.cmd` (asserting the `.cmd`/`.exe`-first
    probe order) and returns `None` when no extension matches.
  - `terminal_state` returns `true` only when `has_config` is true and the CLI
    closure returns true, and does **not** call the closure when `has_config` is
    false (the short-circuit — verified with a closure that records/panics if
    called).
  - `build_terminal_shell_command` produces the expected `up && exec …` string.

## Documentation

Update `README.md`:
- CLI section: document the `code-devcontainer-terminal` command (and a `dterm`
  shorthand parallel to `dcode`).
- Linux and Windows sections: note the new **Open in Devcontainer Terminal**
  context-menu entry and that it requires the `devcontainer` CLI
  (`@devcontainers/cli`) on `PATH`.

## Out of scope (YAGNI)

- Configurable shell or terminal-emulator preference.
- A `docker exec` fallback when the `devcontainer` CLI is absent.
- Reusing/attaching to an existing VS Code window's integrated terminal.
