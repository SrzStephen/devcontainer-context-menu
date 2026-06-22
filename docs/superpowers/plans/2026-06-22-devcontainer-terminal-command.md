# Open in Devcontainer Terminal Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add an "Open in Devcontainer Terminal" action — parallel to the existing "Open in Devcontainer" — that ensures the container is running via the `devcontainer` CLI and drops the user into an interactive shell, exposed on the CLI, Nautilus, and Windows Explorer.

**Architecture:** The project keeps a mirrored cross-platform core: `src/devcontainer_context_menu/devcontainer.py` (Python) and `windows/shell-ext/src/devcontainer.rs` (Rust). The terminal feature adds small shared helpers (resolve the `devcontainer` CLI, build the shell command string) to both cores, then surface-specific glue: inline stdio for the CLI, a spawned terminal emulator for Nautilus, and `wt.exe`/`cmd.exe` for Windows Explorer. The menu item is gated on **both** a devcontainer config being present **and** the `devcontainer` CLI being on `PATH`, so a missing CLI simply hides the item on both desktops.

**Tech Stack:** Python 3.10+ (Typer CLI, `shutil`/`subprocess`, pytest + pytest-mock), Rust (Windows `IExplorerCommand` COM shell extension, `cargo test`), Inno Setup (`installer.iss`), Debian packaging (`debian/build.sh`).

---

## Pre-flight: CLSID reservation

The terminal command needs a **new, distinct** CLSID (the existing open command uses
`7B9E4C2A-1F3D-4E5A-8C6B-9D0E1F2A3B4C`). This plan reserves:

- **u128 form (Rust):** `0xb48bde79_e341_414c_a061_ff88c4de5896`
- **Registry form (Inno Setup):** `B48BDE79-E341-414C-A061-FF88C4DE5896`

Use these exact values everywhere this plan references the terminal CLSID. Do not regenerate.

## File Structure

**Python (shared core + surfaces)**
- `src/devcontainer_context_menu/devcontainer.py` — add CLI-resolution helpers, the shared
  shell-selection snippet, `build_terminal_shell_command`, `open_devcontainer_terminal` (inline),
  and the Linux terminal-emulator resolver + spawn-argv builder (kept here, not in the Nautilus
  module, so they are importable/testable without `gi`).
- `src/devcontainer_context_menu/cli.py` — factor folder validation into a helper; add a second
  Typer app `terminal_app` for `code-devcontainer-terminal`.
- `nautilus/code_devcontainer_nautilus.py` — add the second menu item gated on config **and** CLI
  presence; its handler calls the core spawn-argv builder.
- `pyproject.toml` — add the `code-devcontainer-terminal` console script.
- `tests/test_devcontainer.py`, `tests/test_cli.py` — new tests.

**Rust (shared core + COM glue)**
- `windows/shell-ext/src/devcontainer.rs` — add `resolve_devcontainer_command`,
  `which_in_dirs` (pure, testable probe-order helper) + reordered `which_on_path`,
  `devcontainer_cli_available` (cached), `build_terminal_shell_command`, `terminal_state`,
  and the Windows-only `open_in_devcontainer_terminal` spawn. Tests live in the existing
  `#[cfg(test)] mod tests`.
- `windows/shell-ext/src/com.rs` — add `OpenDevcontainerTerminalCommand`,
  `CLSID_OPEN_DEVCONTAINER_TERMINAL`, its title, and `GetState`/`Invoke`.
- `windows/shell-ext/src/lib.rs` — make the class factory dispatch on the requested CLSID so
  both commands are constructible.

**Packaging & docs**
- `windows/installer.iss` — register the new CLSID + folder/background shell entries.
- `debian/build.sh` — add a `dterm` wrapper.
- `tests/deb/test.sh` — assert `dterm` is installed and runs.
- `README.md` — document the new CLI command and context-menu entry.

---

## Task 1: Python core — CLI resolution helpers

**Files:**
- Modify: `src/devcontainer_context_menu/devcontainer.py`
- Test: `tests/test_devcontainer.py`

- [ ] **Step 1: Write the failing tests**

Add to the end of `tests/test_devcontainer.py`:

```python
# ── devcontainer CLI resolution ───────────────────────────────────────────────


def test_resolve_devcontainer_cli_returns_path():
    with patch(
        "devcontainer_context_menu.devcontainer.shutil.which",
        return_value="/usr/bin/devcontainer",
    ):
        from devcontainer_context_menu.devcontainer import resolve_devcontainer_cli

        assert resolve_devcontainer_cli() == "/usr/bin/devcontainer"


def test_resolve_devcontainer_cli_raises_when_missing():
    from devcontainer_context_menu.devcontainer import resolve_devcontainer_cli

    with (
        patch("devcontainer_context_menu.devcontainer.shutil.which", return_value=None),
        pytest.raises(FileNotFoundError, match="devcontainer.*not found"),
    ):
        resolve_devcontainer_cli()


def test_has_devcontainer_cli_true_when_present():
    from devcontainer_context_menu.devcontainer import has_devcontainer_cli

    with patch(
        "devcontainer_context_menu.devcontainer.shutil.which",
        return_value="/usr/bin/devcontainer",
    ):
        assert has_devcontainer_cli() is True


def test_has_devcontainer_cli_false_when_absent():
    from devcontainer_context_menu.devcontainer import has_devcontainer_cli

    with patch("devcontainer_context_menu.devcontainer.shutil.which", return_value=None):
        assert has_devcontainer_cli() is False
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `uv run pytest tests/test_devcontainer.py -k "devcontainer_cli" -v`
Expected: FAIL with `ImportError: cannot import name 'resolve_devcontainer_cli'` (and the others).

- [ ] **Step 3: Implement the helpers**

In `src/devcontainer_context_menu/devcontainer.py`, add after `open_devcontainer` (end of file):

```python
def resolve_devcontainer_cli() -> str:
    """Path to the `devcontainer` executable, or raise with an install hint."""
    cli = shutil.which("devcontainer")
    if cli is None:
        raise FileNotFoundError(
            "'devcontainer' CLI not found in PATH. "
            "Install it with 'npm install -g @devcontainers/cli' "
            "and ensure 'devcontainer' is in your PATH."
        )
    return cli


def has_devcontainer_cli() -> bool:
    """Non-raising predicate: True if the `devcontainer` CLI is on PATH."""
    return shutil.which("devcontainer") is not None
```

- [ ] **Step 4: Run tests to verify they pass**

Run: `uv run pytest tests/test_devcontainer.py -k "devcontainer_cli" -v`
Expected: PASS (4 tests).

- [ ] **Step 5: Commit**

```bash
git add src/devcontainer_context_menu/devcontainer.py tests/test_devcontainer.py
git commit -m "feat: add devcontainer CLI resolution helpers"
```

---

## Task 2: Python core — shell command string + inline terminal launch

**Files:**
- Modify: `src/devcontainer_context_menu/devcontainer.py`
- Test: `tests/test_devcontainer.py`

- [ ] **Step 1: Write the failing tests**

Add to `tests/test_devcontainer.py`:

```python
# ── build_terminal_shell_command ──────────────────────────────────────────────


def test_build_terminal_shell_command_contains_up_exec_and_path(tmp_path):
    from devcontainer_context_menu.devcontainer import build_terminal_shell_command

    cmd = build_terminal_shell_command(tmp_path)
    assert "devcontainer up --workspace-folder" in cmd
    assert "devcontainer exec --workspace-folder" in cmd
    assert str(tmp_path) in cmd


def test_build_terminal_shell_command_has_bash_then_sh_selection(tmp_path):
    from devcontainer_context_menu.devcontainer import build_terminal_shell_command

    cmd = build_terminal_shell_command(tmp_path)
    assert "command -v bash" in cmd
    assert "exec bash -l" in cmd
    assert "exec sh -l" in cmd


def test_build_terminal_shell_command_keeps_window_open_on_failure(tmp_path):
    from devcontainer_context_menu.devcontainer import build_terminal_shell_command

    cmd = build_terminal_shell_command(tmp_path)
    # The error tail keeps a spawned terminal up so the user can read the error.
    assert "||" in cmd
    assert "read" in cmd


# ── open_devcontainer_terminal (inline) ───────────────────────────────────────


def test_open_devcontainer_terminal_raises_if_no_cli(tmp_path):
    with (
        patch("devcontainer_context_menu.devcontainer.shutil.which", return_value=None),
        pytest.raises(FileNotFoundError, match="devcontainer.*not found"),
    ):
        open_devcontainer_terminal(tmp_path)


def test_open_devcontainer_terminal_runs_up_then_exec(tmp_path):
    with (
        patch(
            "devcontainer_context_menu.devcontainer.shutil.which",
            return_value="/usr/bin/devcontainer",
        ),
        patch("devcontainer_context_menu.devcontainer.subprocess.run") as mock_run,
    ):
        open_devcontainer_terminal(tmp_path)

    assert mock_run.call_count == 2
    up_args = mock_run.call_args_list[0][0][0]
    exec_args = mock_run.call_args_list[1][0][0]
    assert up_args[:2] == ["/usr/bin/devcontainer", "up"]
    assert "--workspace-folder" in up_args
    assert str(tmp_path) in up_args
    assert exec_args[:2] == ["/usr/bin/devcontainer", "exec"]
    assert exec_args[-3:] == ["/bin/sh", "-c", SHELL_SELECTION]
```

Add `open_devcontainer_terminal` and `SHELL_SELECTION` to the import block at the top of
`tests/test_devcontainer.py`:

```python
from devcontainer_context_menu.devcontainer import (
    SHELL_SELECTION,
    build_folder_uri,
    get_container_workspace,
    has_devcontainer_config,
    open_devcontainer,
    open_devcontainer_terminal,
    strip_jsonc_comments,
)
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `uv run pytest tests/test_devcontainer.py -k "terminal_shell_command or devcontainer_terminal" -v`
Expected: FAIL — `ImportError: cannot import name 'SHELL_SELECTION'`.

- [ ] **Step 3: Implement the shell snippet, builder, and inline launcher**

In `src/devcontainer_context_menu/devcontainer.py`, add `import shlex` to the import block at
the top (alphabetical, before `import shutil`):

```python
import shlex
import shutil
```

Then add after the CLI helpers from Task 1:

```python
# Prefer an interactive login bash; fall back to sh when bash is absent in the
# image. Reused by both the inline launcher and the spawned-terminal command.
SHELL_SELECTION = "command -v bash >/dev/null 2>&1 && exec bash -l || exec sh -l"

_CLI_HINT = (
    "devcontainer CLI not found or container failed to start. "
    "Install '@devcontainers/cli' and check the config."
)


def build_terminal_shell_command(folder: Path) -> str:
    """Single-line shell command for a *spawned* terminal: bring the container up,
    exec a shell in it, and keep the window open if anything fails."""
    quoted = shlex.quote(str(folder))
    up = f"devcontainer up --workspace-folder {quoted}"
    exec_ = (
        f"devcontainer exec --workspace-folder {quoted} "
        f"/bin/sh -c {shlex.quote(SHELL_SELECTION)}"
    )
    tail = f'{{ echo {shlex.quote(_CLI_HINT)}; printf "Press Enter to close..."; read _; }}'
    return f"{up} && {exec_} || {tail}"


def open_devcontainer_terminal(folder: Path) -> None:
    """Inline path for the CLI: the user is already in a terminal, so run with
    inherited stdio. Raises FileNotFoundError when the CLI is absent."""
    cli = resolve_devcontainer_cli()
    workspace = str(folder)
    subprocess.run([cli, "up", "--workspace-folder", workspace], check=True)
    subprocess.run(
        [cli, "exec", "--workspace-folder", workspace, "/bin/sh", "-c", SHELL_SELECTION]
    )
```

- [ ] **Step 4: Run tests to verify they pass**

Run: `uv run pytest tests/test_devcontainer.py -k "terminal_shell_command or devcontainer_terminal" -v`
Expected: PASS (5 tests).

- [ ] **Step 5: Commit**

```bash
git add src/devcontainer_context_menu/devcontainer.py tests/test_devcontainer.py
git commit -m "feat: build terminal shell command and inline launcher"
```

---

## Task 3: Python core — Linux terminal-emulator resolution + spawn argv

**Files:**
- Modify: `src/devcontainer_context_menu/devcontainer.py`
- Test: `tests/test_devcontainer.py`

- [ ] **Step 1: Write the failing tests**

Add to `tests/test_devcontainer.py`:

```python
# ── terminal-emulator resolution ──────────────────────────────────────────────


def test_resolve_terminal_emulator_prefers_x_terminal_emulator():
    from devcontainer_context_menu.devcontainer import resolve_terminal_emulator

    # Everything is "present"; x-terminal-emulator must win, with the -e flag.
    with patch(
        "devcontainer_context_menu.devcontainer.shutil.which",
        side_effect=lambda name: f"/usr/bin/{name}",
    ):
        term, flag = resolve_terminal_emulator()
    assert term == "/usr/bin/x-terminal-emulator"
    assert flag == "-e"


def test_resolve_terminal_emulator_gnome_uses_double_dash():
    from devcontainer_context_menu.devcontainer import resolve_terminal_emulator

    # Only gnome-terminal present -> uses the "--" exec flag.
    def which(name):
        return "/usr/bin/gnome-terminal" if name == "gnome-terminal" else None

    with patch("devcontainer_context_menu.devcontainer.shutil.which", side_effect=which):
        term, flag = resolve_terminal_emulator()
    assert term == "/usr/bin/gnome-terminal"
    assert flag == "--"


def test_resolve_terminal_emulator_none_when_nothing_found():
    from devcontainer_context_menu.devcontainer import resolve_terminal_emulator

    with patch("devcontainer_context_menu.devcontainer.shutil.which", return_value=None):
        assert resolve_terminal_emulator() is None


def test_build_terminal_spawn_argv_assembles_full_command(tmp_path):
    from devcontainer_context_menu.devcontainer import build_terminal_spawn_argv

    def which(name):
        return "/usr/bin/xterm" if name == "xterm" else None

    with patch("devcontainer_context_menu.devcontainer.shutil.which", side_effect=which):
        argv = build_terminal_spawn_argv(tmp_path)

    assert argv[0] == "/usr/bin/xterm"
    assert argv[1] == "-e"
    assert argv[2] == "sh"
    assert argv[3] == "-c"
    assert "devcontainer up" in argv[4]


def test_build_terminal_spawn_argv_none_when_no_terminal(tmp_path):
    from devcontainer_context_menu.devcontainer import build_terminal_spawn_argv

    with patch("devcontainer_context_menu.devcontainer.shutil.which", return_value=None):
        assert build_terminal_spawn_argv(tmp_path) is None
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `uv run pytest tests/test_devcontainer.py -k "terminal_emulator or terminal_spawn_argv" -v`
Expected: FAIL — `ImportError: cannot import name 'resolve_terminal_emulator'`.

- [ ] **Step 3: Implement the resolver and argv builder**

In `src/devcontainer_context_menu/devcontainer.py`, add after `open_devcontainer_terminal`:

```python
# Terminal emulators probed in order. x-terminal-emulator (Debian's configured
# default) is tried first. gnome-terminal needs "--" before the command; the rest
# (including x-terminal-emulator) take "-e".
_TERMINAL_EMULATORS: list[tuple[str, str]] = [
    ("x-terminal-emulator", "-e"),
    ("gnome-terminal", "--"),
    ("konsole", "-e"),
    ("xfce4-terminal", "-e"),
    ("xterm", "-e"),
]


def resolve_terminal_emulator() -> tuple[str, str] | None:
    """Return (terminal_path, exec_flag) for the first available emulator, else None."""
    for name, flag in _TERMINAL_EMULATORS:
        found = shutil.which(name)
        if found is not None:
            return found, flag
    return None


def build_terminal_spawn_argv(folder: Path) -> list[str] | None:
    """Full argv to spawn a terminal running the devcontainer shell command, or
    None when no terminal emulator is available."""
    resolved = resolve_terminal_emulator()
    if resolved is None:
        return None
    term, flag = resolved
    return [term, flag, "sh", "-c", build_terminal_shell_command(folder)]
```

- [ ] **Step 4: Run tests to verify they pass**

Run: `uv run pytest tests/test_devcontainer.py -k "terminal_emulator or terminal_spawn_argv" -v`
Expected: PASS (5 tests).

- [ ] **Step 5: Commit**

```bash
git add src/devcontainer_context_menu/devcontainer.py tests/test_devcontainer.py
git commit -m "feat: resolve terminal emulator and build spawn argv"
```

---

## Task 4: CLI entrypoint — `code-devcontainer-terminal`

**Files:**
- Modify: `src/devcontainer_context_menu/cli.py`
- Modify: `pyproject.toml`
- Test: `tests/test_cli.py`

- [ ] **Step 1: Write the failing tests**

Replace the import block at the top of `tests/test_cli.py`:

```python
"""Tests for the dcode / dterm CLIs."""

from pathlib import Path
from unittest.mock import patch

from typer.testing import CliRunner

from devcontainer_context_menu.cli import app, terminal_app

runner = CliRunner()
```

Then add at the end of `tests/test_cli.py`:

```python
# ── terminal_app (code-devcontainer-terminal) ─────────────────────────────────


def test_dterm_explicit_path_calls_open_terminal(tmp_path):
    with patch(
        "devcontainer_context_menu.cli.open_devcontainer_terminal"
    ) as mock_open:
        result = runner.invoke(terminal_app, [str(tmp_path)])
    assert result.exit_code == 0
    mock_open.assert_called_once_with(tmp_path)


def test_dterm_nonexistent_path_exits_1():
    result = runner.invoke(terminal_app, ["/nonexistent/path/xyz123"])
    assert result.exit_code == 1
    assert "not an existing directory" in result.output


def test_dterm_default_uses_cwd(tmp_path, monkeypatch):
    monkeypatch.chdir(tmp_path)
    with patch(
        "devcontainer_context_menu.cli.open_devcontainer_terminal"
    ) as mock_open:
        result = runner.invoke(terminal_app, [])
    assert result.exit_code == 0
    mock_open.assert_called_once()
    called_path: Path = mock_open.call_args[0][0]
    assert called_path.resolve() == tmp_path.resolve()
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `uv run pytest tests/test_cli.py -k dterm -v`
Expected: FAIL — `ImportError: cannot import name 'terminal_app'`.

- [ ] **Step 3: Refactor validation and add the second app**

Replace the entire contents of `src/devcontainer_context_menu/cli.py` with:

```python
"""CLI entrypoints — dcode (GUI) and dterm (in-container shell)."""

from __future__ import annotations

from pathlib import Path

import typer

from devcontainer_context_menu.devcontainer import (
    open_devcontainer,
    open_devcontainer_terminal,
)

app = typer.Typer(help="Open a folder in a VS Code devcontainer.")
terminal_app = typer.Typer(help="Open a shell inside a folder's devcontainer.")


def _resolve_folder(path: Path | None) -> Path:
    """Default to cwd and validate the folder exists, else exit non-zero."""
    folder = path if path is not None else Path.cwd()
    if not folder.is_dir():
        typer.echo(f"Error: '{folder}' is not an existing directory.")
        raise typer.Exit(code=1)
    return folder


@app.command()
def main(
    path: Path = typer.Argument(  # noqa: B008
        default=None,
        help="Folder to open. Defaults to the current directory.",
    ),
) -> None:
    open_devcontainer(_resolve_folder(path))


@terminal_app.command()
def terminal(
    path: Path = typer.Argument(  # noqa: B008
        default=None,
        help="Folder whose devcontainer to open a shell in. Defaults to cwd.",
    ),
) -> None:
    open_devcontainer_terminal(_resolve_folder(path))


if __name__ == "__main__":
    app()
```

- [ ] **Step 4: Run the full CLI test file (covers both apps)**

Run: `uv run pytest tests/test_cli.py -v`
Expected: PASS (existing dcode tests + 3 new dterm tests). The refactor must not break the
existing `test_dcode_*` tests.

- [ ] **Step 5: Register the console script**

In `pyproject.toml`, change the `[project.scripts]` section to:

```toml
[project.scripts]
code-devcontainer = "devcontainer_context_menu.cli:app"
code-devcontainer-terminal = "devcontainer_context_menu.cli:terminal_app"
```

- [ ] **Step 6: Verify the entrypoint installs and runs**

Run: `uv sync && uv run code-devcontainer-terminal --help`
Expected: Typer help text for the terminal command, exit 0.

- [ ] **Step 7: Commit**

```bash
git add src/devcontainer_context_menu/cli.py pyproject.toml tests/test_cli.py
git commit -m "feat: add code-devcontainer-terminal CLI entrypoint"
```

---

## Task 5: Nautilus — second menu item gated on config + CLI

**Files:**
- Modify: `nautilus/code_devcontainer_nautilus.py`

> Note: this module imports `gi`/`Nautilus`, so it is not unit-tested in CI (the deb
> integration test in `tests/deb/test.sh` only imports it headlessly). The testable logic
> lives in the core (`build_terminal_spawn_argv`, covered in Task 3). Keep this handler thin.

- [ ] **Step 1: Update imports and add the spawn handler**

Replace the contents of `nautilus/code_devcontainer_nautilus.py` with:

```python
"""Nautilus extension — adds 'Open in Devcontainer' and 'Open in Devcontainer
Terminal' to the context menu."""

from __future__ import annotations

import subprocess
import urllib.parse
from pathlib import Path

import gi

for _v in ("4.1", "4.0", "3.0"):
    try:
        gi.require_version("Nautilus", _v)
        break
    except ValueError:
        continue
gi.require_version("GLib", "2.0")

from gi.repository import GLib, GObject, Nautilus  # noqa: E402

from devcontainer_context_menu.devcontainer import (  # noqa: E402
    build_terminal_spawn_argv,
    has_devcontainer_cli,
    has_devcontainer_config,
    open_devcontainer,
)

_LABEL = "Open in Devcontainer"
_TIP = "Open this folder in a VS Code devcontainer"
_TERM_LABEL = "Open in Devcontainer Terminal"
_TERM_TIP = "Open a shell inside this folder's devcontainer"


class DevcontainerMenuProvider(GObject.GObject, Nautilus.MenuProvider):
    @staticmethod
    def _uri_to_path(uri: str) -> Path:
        return Path(urllib.parse.unquote(GLib.filename_from_uri(uri)[0]))

    def _open(self, _menu: Nautilus.MenuItem, uri: str) -> None:
        open_devcontainer(self._uri_to_path(uri))

    def _open_terminal(self, _menu: Nautilus.MenuItem, uri: str) -> None:
        argv = build_terminal_spawn_argv(self._uri_to_path(uri))
        if argv is not None:
            subprocess.Popen(argv)

    def _items_for(self, path: Path, suffix: str) -> list[Nautilus.MenuItem]:
        if not has_devcontainer_config(path):
            return []
        items: list[Nautilus.MenuItem] = []
        open_item = Nautilus.MenuItem(
            name=f"DevcontainerMenuProvider::open{suffix}",
            label=_LABEL,
            tip=_TIP,
        )
        open_item.connect("activate", self._open, path.as_uri())
        items.append(open_item)
        # Terminal item only when the devcontainer CLI is available.
        if has_devcontainer_cli():
            term_item = Nautilus.MenuItem(
                name=f"DevcontainerMenuProvider::terminal{suffix}",
                label=_TERM_LABEL,
                tip=_TERM_TIP,
            )
            term_item.connect("activate", self._open_terminal, path.as_uri())
            items.append(term_item)
        return items

    def get_file_items(self, *args: object) -> list[Nautilus.MenuItem]:
        # Nautilus 4.x passes (files); Nautilus 3.x passes (window, files).
        files: list[Nautilus.FileInfo] = args[-1]  # type: ignore[assignment]
        if len(files) != 1 or not files[0].is_directory():
            return []
        return self._items_for(self._uri_to_path(files[0].get_uri()), "")

    def get_background_items(self, *args: object) -> list[Nautilus.MenuItem]:
        # Nautilus 4.x passes (folder); Nautilus 3.x passes (window, folder).
        current_folder: Nautilus.FileInfo = args[-1]  # type: ignore[assignment]
        return self._items_for(self._uri_to_path(current_folder.get_uri()), "_bg")
```

> Why `path.as_uri()` in the handlers: the existing code passed the raw Nautilus URI through
> `connect`; round-tripping through `_uri_to_path`/`as_uri` keeps both handlers working off a
> normalized filesystem path and removes the duplicated per-branch item construction.

- [ ] **Step 2: Verify it imports headlessly**

Run:
```bash
PYTHONPATH=src python3 -c "
import importlib.util
spec = importlib.util.spec_from_file_location(
    'code_devcontainer_nautilus', 'nautilus/code_devcontainer_nautilus.py')
mod = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mod)
print('import ok')
"
```
Expected: `import ok` (requires `python3-gi`/`gir1.2-nautilus` locally; if `gi` is not installed
in this environment, this exact check is what `tests/deb/test.sh` runs inside the deb container —
note that and proceed).

- [ ] **Step 3: Lint**

Run: `uvx ruff check nautilus/code_devcontainer_nautilus.py`
Expected: no errors.

- [ ] **Step 4: Commit**

```bash
git add nautilus/code_devcontainer_nautilus.py
git commit -m "feat: add Nautilus terminal menu item gated on CLI presence"
```

---

## Task 6: Rust core — `which_in_dirs` probe order + reordered `which_on_path`

**Files:**
- Modify: `windows/shell-ext/src/devcontainer.rs`

- [ ] **Step 1: Write the failing tests**

In `windows/shell-ext/src/devcontainer.rs`, inside `#[cfg(test)] mod tests`, add (before the
`tempdir` helper):

```rust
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
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path windows/shell-ext/Cargo.toml which_in_dirs`
Expected: FAIL to compile — `cannot find function 'which_in_dirs'`.

- [ ] **Step 3: Extract the pure probe helper and reorder extensions**

In `windows/shell-ext/src/devcontainer.rs`, replace the existing `which_on_path` function
(the `#[cfg(windows)] fn which_on_path` block, lines ~154-168) with:

```rust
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
```

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path windows/shell-ext/Cargo.toml which_in_dirs`
Expected: PASS (3 tests).

- [ ] **Step 5: Confirm the full Rust suite still builds and passes**

Run: `cargo test --manifest-path windows/shell-ext/Cargo.toml`
Expected: PASS (existing tests + 3 new).

- [ ] **Step 6: Commit**

```bash
git add windows/shell-ext/src/devcontainer.rs
git commit -m "feat: extract testable PATH probe with cmd/exe-first ordering"
```

---

## Task 7: Rust core — `resolve_devcontainer_command` + `build_terminal_shell_command`

**Files:**
- Modify: `windows/shell-ext/src/devcontainer.rs`

- [ ] **Step 1: Write the failing tests**

In the `#[cfg(test)] mod tests` block, add:

```rust
    #[test]
    fn resolve_devcontainer_prefers_path_hit() {
        let resolved =
            resolve_devcontainer_command(|_| Some("C:\\path\\devcontainer.cmd".into()));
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
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path windows/shell-ext/Cargo.toml -- resolve_devcontainer build_terminal_shell`
Expected: FAIL to compile — `cannot find function 'resolve_devcontainer_command'`.

- [ ] **Step 3: Implement the resolver, shell-selection constant, and builder**

In `windows/shell-ext/src/devcontainer.rs`, add after `resolve_code_command` (after line ~132):

```rust
/// Resolve the `devcontainer` CLI. `which` looks it up on PATH. Injected for
/// testability; returns None when the CLI is absent (no fallback path —
/// unlike `code`, the CLI has no standard install location).
pub fn resolve_devcontainer_command(which: impl Fn(&str) -> Option<String>) -> Option<String> {
    which("devcontainer")
}

/// Prefer an interactive login bash; fall back to sh. Mirrors the Python
/// `SHELL_SELECTION`. Reused by `build_terminal_shell_command`.
pub const SHELL_SELECTION: &str = "command -v bash >/dev/null 2>&1 && exec bash -l || exec sh -l";

/// Wrap a string in POSIX single quotes (mirrors Python `shlex.quote` for the
/// quoting style this command needs): close-quote, escaped quote, reopen.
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
```

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path windows/shell-ext/Cargo.toml -- resolve_devcontainer build_terminal_shell`
Expected: PASS (3 tests).

- [ ] **Step 5: Commit**

```bash
git add windows/shell-ext/src/devcontainer.rs
git commit -m "feat: add Rust devcontainer resolver and terminal shell command"
```

---

## Task 8: Rust core — `terminal_state` gate + cached availability + Windows spawn

**Files:**
- Modify: `windows/shell-ext/src/devcontainer.rs`

- [ ] **Step 1: Write the failing tests**

In the `#[cfg(test)] mod tests` block, add:

```rust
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
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path windows/shell-ext/Cargo.toml terminal_state`
Expected: FAIL to compile — `cannot find function 'terminal_state'`.

- [ ] **Step 3: Implement the gate, cached probe, and Windows spawn**

In `windows/shell-ext/src/devcontainer.rs`, add after `build_terminal_shell_command`:

```rust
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

/// Spawn the default shell inside the container via Windows Terminal. Launch
/// `wt.exe` (no profile arg -> the configured default shell) running the shell
/// command; fall back to `cmd.exe` when `wt.exe` is absent. CLI presence is
/// already enforced by `GetState`, so this does not re-check it.
#[cfg(windows)]
pub fn open_in_devcontainer_terminal(folder: &Path) -> Result<(), String> {
    use std::process::Command;

    let shell_cmd = build_terminal_shell_command(folder);
    if which_on_path("wt").is_some() {
        Command::new("wt.exe")
            .args(["sh", "-c", &shell_cmd])
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Failed to launch Windows Terminal: {e}"))
    } else {
        Command::new("cmd.exe")
            .args(["/c", "sh", "-c", &shell_cmd])
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Failed to launch cmd.exe: {e}"))
    }
}
```

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path windows/shell-ext/Cargo.toml terminal_state`
Expected: PASS (3 tests).

- [ ] **Step 5: Confirm the full Rust suite still passes**

Run: `cargo test --manifest-path windows/shell-ext/Cargo.toml`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add windows/shell-ext/src/devcontainer.rs
git commit -m "feat: add terminal_state gate, cached CLI probe, and Windows spawn"
```

---

## Task 9: Rust COM — `OpenDevcontainerTerminalCommand`

**Files:**
- Modify: `windows/shell-ext/src/com.rs`

> Note: `com.rs` is `#[cfg(windows)]`-only and not exercised by `cargo test` on Linux. The
> implementation mirrors the existing `OpenDevcontainerCommand` exactly; verification is by
> compile-check in Task 11 (cross-build) and behavioral parity with the open command.

- [ ] **Step 1: Add the terminal CLSID and title**

In `windows/shell-ext/src/com.rs`, after the existing `CLSID_OPEN_DEVCONTAINER` and `MENU_TITLE`
(after line ~17), add:

```rust
/// Fixed CLSID for the terminal command. Distinct from CLSID_OPEN_DEVCONTAINER.
/// See plan pre-flight (B48BDE79-E341-414C-A061-FF88C4DE5896).
pub const CLSID_OPEN_DEVCONTAINER_TERMINAL: GUID =
    GUID::from_u128(0xb48bde79_e341_414c_a061_ff88c4de5896);

const MENU_TITLE_TERMINAL: PCWSTR = w!("Open in Devcontainer Terminal");
```

- [ ] **Step 2: Add the terminal command implementation**

In `windows/shell-ext/src/com.rs`, after the closing brace of `impl IExplorerCommand_Impl for
OpenDevcontainerCommand_Impl` (after line ~64), add:

```rust
/// The terminal command: visible only when a config is present AND the
/// `devcontainer` CLI is on PATH; opens a shell in the container.
#[implement(IExplorerCommand)]
pub struct OpenDevcontainerTerminalCommand;

impl IExplorerCommand_Impl for OpenDevcontainerTerminalCommand_Impl {
    fn GetTitle(&self, _items: Option<&IShellItemArray>) -> Result<PWSTR> {
        Ok(copy_to_pwstr(MENU_TITLE_TERMINAL))
    }

    fn GetIcon(&self, _items: Option<&IShellItemArray>) -> Result<PWSTR> {
        Err(E_NOTIMPL.into())
    }

    fn GetToolTip(&self, _items: Option<&IShellItemArray>) -> Result<PWSTR> {
        Err(E_NOTIMPL.into())
    }

    fn GetCanonicalName(&self) -> Result<GUID> {
        Ok(CLSID_OPEN_DEVCONTAINER_TERMINAL)
    }

    fn GetState(&self, items: Option<&IShellItemArray>, _slow: BOOL) -> Result<u32> {
        // Cheapest-first: has_config (per-folder stats) before the CLI probe.
        // Rust && laziness means an ordinary folder never touches PATH.
        let enabled = match clicked_folder(items) {
            Some(path) => devcontainer::terminal_state(
                devcontainer::has_config(&path),
                devcontainer::devcontainer_cli_available,
            ),
            None => false,
        };
        if enabled {
            Ok(ECS_ENABLED.0 as u32)
        } else {
            Ok(ECS_HIDDEN.0 as u32)
        }
    }

    fn Invoke(&self, items: Option<&IShellItemArray>, _ctx: Option<&IBindCtx>) -> Result<()> {
        // No error dialog for the terminal command: the spawned terminal's
        // error-tail keeps the window open to show failures.
        if let Some(path) = clicked_folder(items) {
            let _ = devcontainer::open_in_devcontainer_terminal(&path);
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
```

- [ ] **Step 3: Commit**

```bash
git add windows/shell-ext/src/com.rs
git commit -m "feat: add OpenDevcontainerTerminalCommand IExplorerCommand"
```

---

## Task 10: Rust COM glue — dispatch the class factory on CLSID

**Files:**
- Modify: `windows/shell-ext/src/lib.rs`

- [ ] **Step 1: Update the import to pull in both commands and the terminal CLSID**

In `windows/shell-ext/src/lib.rs`, replace line 17:

```rust
    use crate::com::{OpenDevcontainerCommand, CLSID_OPEN_DEVCONTAINER};
```

with:

```rust
    use crate::com::{
        OpenDevcontainerCommand, OpenDevcontainerTerminalCommand, CLSID_OPEN_DEVCONTAINER,
        CLSID_OPEN_DEVCONTAINER_TERMINAL,
    };
```

- [ ] **Step 2: Make the factory hold a CLSID and dispatch in CreateInstance**

In `windows/shell-ext/src/lib.rs`, replace the `Factory` struct and its `CreateInstance` (lines
~22-37):

```rust
    #[implement(IClassFactory)]
    struct Factory;
```

and

```rust
        fn CreateInstance(
            &self,
            outer: Option<&IUnknown>,
            iid: *const GUID,
            object: *mut *mut core::ffi::c_void,
        ) -> Result<()> {
            if outer.is_some() {
                return Err(CLASS_E_NOAGGREGATION.into());
            }
            let command: IExplorerCommand = OpenDevcontainerCommand.into();
            unsafe { command.query(iid, object).ok() }
        }
```

with:

```rust
    #[implement(IClassFactory)]
    struct Factory {
        clsid: GUID,
    }
```

and

```rust
        fn CreateInstance(
            &self,
            outer: Option<&IUnknown>,
            iid: *const GUID,
            object: *mut *mut core::ffi::c_void,
        ) -> Result<()> {
            if outer.is_some() {
                return Err(CLASS_E_NOAGGREGATION.into());
            }
            let command: IExplorerCommand = if self.clsid == CLSID_OPEN_DEVCONTAINER_TERMINAL {
                OpenDevcontainerTerminalCommand.into()
            } else {
                OpenDevcontainerCommand.into()
            };
            unsafe { command.query(iid, object).ok() }
        }
```

- [ ] **Step 3: Make DllGetClassObject recognize both CLSIDs**

In `windows/shell-ext/src/lib.rs`, replace the body of `DllGetClassObject` (lines ~55-61):

```rust
        unsafe {
            if rclsid.is_null() || *rclsid != CLSID_OPEN_DEVCONTAINER {
                return CLASS_E_CLASSNOTAVAILABLE;
            }
            let factory: IClassFactory = Factory.into();
            factory.query(riid, object)
        }
```

with:

```rust
        unsafe {
            if rclsid.is_null()
                || (*rclsid != CLSID_OPEN_DEVCONTAINER
                    && *rclsid != CLSID_OPEN_DEVCONTAINER_TERMINAL)
            {
                return CLASS_E_CLASSNOTAVAILABLE;
            }
            let factory: IClassFactory = Factory { clsid: *rclsid }.into();
            factory.query(riid, object)
        }
```

- [ ] **Step 4: Verify the non-Windows build still compiles**

Run: `cargo test --manifest-path windows/shell-ext/Cargo.toml`
Expected: PASS (the `dll`/`com` modules are `#[cfg(windows)]`, so this confirms the core changes
still build and test on Linux; the Windows glue is compile-checked in Task 11).

- [ ] **Step 5: Commit**

```bash
git add windows/shell-ext/src/lib.rs
git commit -m "feat: dispatch class factory on requested CLSID"
```

---

## Task 11: Cross-compile the Windows DLL (compile-check the COM glue)

**Files:** none (build verification only)

- [ ] **Step 1: Cross-build the DLL for Windows**

Run: `just build-exe` if a Windows toolchain/installer is available; otherwise the minimal
compile check:
```bash
docker run --rm -v "$PWD:/workspace" -w /workspace rust:slim-bookworm bash -c \
  "apt-get update -qq && apt-get install -y -qq mingw-w64 && \
   rustup target add x86_64-pc-windows-gnu && \
   cargo build --release --target x86_64-pc-windows-gnu \
     --manifest-path windows/shell-ext/Cargo.toml"
```
Expected: build succeeds. This is the only place the `#[cfg(windows)]` `com.rs`/`lib.rs`/
`open_in_devcontainer_terminal`/`devcontainer_cli_available` code is actually compiled — fix any
Windows-only errors here (e.g. unused imports, type mismatches in the new command).

- [ ] **Step 2: Commit any fixes**

If fixes were needed:
```bash
git add windows/shell-ext/src/
git commit -m "fix: resolve Windows-only build errors for terminal command"
```
Otherwise skip.

---

## Task 12: Installer — register the terminal CLSID and shell entries

**Files:**
- Modify: `windows/installer.iss`

- [ ] **Step 1: Add the COM registration and shell handlers for the new CLSID**

In `windows/installer.iss`, in the `[Registry]` section, after the existing
`Directory\Background\shell\OpenInDevcontainer` line (line 24), add:

```
; ── Terminal command (CLSID B48BDE79-E341-414C-A061-FF88C4DE5896) ──
; Register the second COM server (same DLL, apartment-threaded).
Root: HKCU; Subkey: "Software\Classes\CLSID\{{B48BDE79-E341-414C-A061-FF88C4DE5896}"; ValueType: string; ValueName: ""; ValueData: "Open in Devcontainer Terminal"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\CLSID\{{B48BDE79-E341-414C-A061-FF88C4DE5896}\InprocServer32"; ValueType: string; ValueName: ""; ValueData: "{userappdata}\OpenInDevcontainer\open_devcontainer.dll"
Root: HKCU; Subkey: "Software\Classes\CLSID\{{B48BDE79-E341-414C-A061-FF88C4DE5896}\InprocServer32"; ValueType: string; ValueName: "ThreadingModel"; ValueData: "Apartment"

; Attach the terminal command to folders and to the folder background.
Root: HKCU; Subkey: "Software\Classes\Directory\shell\OpenInDevcontainerTerminal"; ValueType: string; ValueName: "ExplorerCommandHandler"; ValueData: "{{B48BDE79-E341-414C-A061-FF88C4DE5896}"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Directory\Background\shell\OpenInDevcontainerTerminal"; ValueType: string; ValueName: "ExplorerCommandHandler"; ValueData: "{{B48BDE79-E341-414C-A061-FF88C4DE5896}"; Flags: uninsdeletekey
```

> Note: in Inno Setup the leading `{{` is an escaped literal `{`, matching the existing entries
> for the open command. The DLL path and `[Files]`/`[UninstallDelete]` sections are unchanged —
> one DLL serves both CLSIDs.

- [ ] **Step 2: Commit**

```bash
git add windows/installer.iss
git commit -m "feat: register terminal command CLSID and shell handlers"
```

---

## Task 13: Debian packaging — `dterm` wrapper

**Files:**
- Modify: `debian/build.sh`
- Modify: `tests/deb/test.sh`

- [ ] **Step 1: Add the `dterm` wrapper to the deb build**

In `debian/build.sh`, after the `dcode` wrapper block (after line 42, the `chmod 0755
"$PKG/usr/bin/dcode"` line), add:

```bash
# dterm wrapper (opens a shell in the container)
cat > "$PKG/usr/bin/dterm" << 'WRAPPER'
#!/bin/sh
exec python3 -c "from devcontainer_context_menu.cli import terminal_app; terminal_app()" "$@"
WRAPPER
chmod 0755 "$PKG/usr/bin/dterm"
```

> Why `-c` rather than `python3 -m …cli`: running the module as `__main__` invokes `app()` (the
> GUI command). The terminal entrypoint is the separate `terminal_app`, so the wrapper imports
> and calls it directly — mirroring what the `code-devcontainer-terminal` console script does.

- [ ] **Step 2: Add a `dterm` check to the deb integration test**

In `tests/deb/test.sh`, after the existing `dcode --help` line (line 6), add:

```bash
command -v dterm
dterm --help
```

- [ ] **Step 3: Run the deb integration test**

Run: `just test-deb` (builds the `.deb` in Docker and runs `tests/deb/test.sh` against it).
Expected: `All checks passed.` — `dterm` is on PATH, `dterm --help` exits 0, and the Nautilus
module still imports.

> If Docker is unavailable in this environment, note that and rely on Task 4's `uv run
> code-devcontainer-terminal --help` check plus CI for the deb path.

- [ ] **Step 4: Commit**

```bash
git add debian/build.sh tests/deb/test.sh
git commit -m "feat: add dterm wrapper to deb package"
```

---

## Task 14: Documentation

**Files:**
- Modify: `README.md`

- [ ] **Step 1: Document the terminal CLI command**

In `README.md`, replace the `## CLI` section body:

```sh
dcode              # opens the current directory
dcode ~/my-project # opens the specified directory
```

with:

```sh
dcode              # open the current directory in the VS Code devcontainer GUI
dcode ~/my-project # open the specified directory in the GUI

dterm              # open a shell inside the current directory's devcontainer
dterm ~/my-project # open a shell inside the specified directory's devcontainer
```

Then add a paragraph below that block:

```markdown
`dterm` (the `code-devcontainer-terminal` entrypoint) requires the
[`devcontainer` CLI](https://github.com/devcontainers/cli) on your `PATH`
(`npm install -g @devcontainers/cli`). It runs `devcontainer up` to start the
container if needed, then opens a login shell (`bash` when available, otherwise
`sh`) inside it.
```

- [ ] **Step 2: Document the Nautilus terminal entry**

In `README.md`, in the `## Linux — Nautilus context menu` section, after the paragraph ending
"The entry only appears for folders that have a config.", add:

```markdown
When the `devcontainer` CLI (`@devcontainers/cli`) is also on your `PATH`, a
second entry, **Open in Devcontainer Terminal**, appears alongside it and opens
a shell inside the running container. If the CLI is not installed, only **Open
in Devcontainer** is shown.
```

- [ ] **Step 3: Document the Windows terminal entry**

In `README.md`, in the `## Windows — Explorer context menu` section, after the paragraph ending
'Uninstall from **Settings → Apps** ("Open in Devcontainer").', add:

```markdown
When the `devcontainer` CLI (`@devcontainers/cli`) is on your `PATH`, a second
entry, **Open in Devcontainer Terminal**, appears and opens a shell inside the
running container using Windows Terminal (falling back to `cmd.exe`). If the CLI
is not installed, the terminal entry is hidden.
```

- [ ] **Step 4: Commit**

```bash
git add README.md
git commit -m "docs: document devcontainer terminal command and menu entries"
```

---

## Task 15: Full verification pass

**Files:** none (verification only)

- [ ] **Step 1: Run the full Python suite with coverage**

Run: `just test-py`
Expected: PASS, all tests green.

- [ ] **Step 2: Run the Rust suite**

Run: `just test-rust`
Expected: PASS, including the new `which_in_dirs`, `resolve_devcontainer`,
`build_terminal_shell_command`, and `terminal_state` tests.

- [ ] **Step 3: Lint and typecheck**

Run: `just lint && just typecheck`
Expected: no errors.

- [ ] **Step 4: Confirm both console scripts resolve**

Run: `uv run code-devcontainer --help && uv run code-devcontainer-terminal --help`
Expected: both print help and exit 0.

- [ ] **Step 5: Final commit (only if lint/format made changes)**

```bash
git add -A
git commit -m "chore: lint and format for terminal command"
```
Otherwise skip.

---

## Self-Review notes (for the executor)

Spec coverage cross-check:
- `resolve_devcontainer_cli` / `has_devcontainer_cli` → Task 1.
- `build_terminal_shell_command` (Python) + shared shell snippet → Task 2.
- `open_devcontainer_terminal` (inline) → Task 2.
- Terminal-emulator resolution (x-terminal-emulator first, per-terminal exec flag) → Task 3.
- `code-devcontainer-terminal` entrypoint + shared validation helper + `pyproject` script → Task 4.
- Nautilus second item gated on config **and** CLI → Task 5.
- Rust `resolve_devcontainer_command`, `which_on_path` reorder (`.cmd`/`.exe` first),
  `devcontainer_cli_available` cache, `build_terminal_shell_command`, `terminal_state`,
  Windows spawn → Tasks 6, 7, 8.
- `OpenDevcontainerTerminalCommand` with new CLSID + COM factory dispatch → Tasks 9, 10.
- `installer.iss` CLSID + shell entries → Task 12.
- README docs → Task 14.
- `dterm` shorthand (deb) → Task 13.

Type/name consistency: `SHELL_SELECTION` (Python const) ↔ `SHELL_SELECTION` (Rust const);
`build_terminal_shell_command` matches in both languages; `terminal_state(has_config,
cli_available)` signature matches its `com.rs` call site; CLSID `B48BDE79-…` is identical in
`com.rs`, `lib.rs` (via the const), and `installer.iss`.
