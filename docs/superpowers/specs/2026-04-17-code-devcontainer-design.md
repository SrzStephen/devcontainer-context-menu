# code-devcontainer Design Spec

**Date:** 2026-04-17  
**Status:** Approved

## Overview

A cross-platform tool for opening folders as VS Code devcontainers from context menus (Windows Explorer, Linux Nautilus) and the command line.

- **Package name:** `code-devcontainer`
- **PyPI/uvx installable:** yes (`pip install code-devcontainer`, `uvx code-devcontainer`)
- **CLI command:** `dcode`
- **Linux packaging:** `.deb` (installs CLI + Nautilus extension)
- **Windows:** PowerShell script installs an Explorer context menu entry

---

## Repository Structure

```
code-devcontainer/
├── src/
│   └── code_devcontainer/
│       ├── __init__.py
│       ├── cli.py            # dcode <path> Typer command
│       └── devcontainer.py   # shared core: JSONC, URI, launch
├── nautilus/
│   └── code_devcontainer_nautilus.py  # Nautilus extension script
├── windows/
│   └── open-devcontainer.ps1 # Windows Explorer context menu installer
├── debian/
│   ├── build.sh              # builds .deb from staged files
│   └── DEBIAN/
│       └── control           # package metadata + dependencies
├── .github/
│   └── workflows/
│       └── release.yml
├── pyproject.toml
├── justfile
└── README.md
```

---

## Components

### 1. Core Module (`src/code_devcontainer/devcontainer.py`)

Shared logic used by both the CLI and the Nautilus extension.

**Functions:**

- `strip_jsonc_comments(text: str) -> str`  
  Strips `//` and `/* */` comments from JSONC text using a character-by-character parser (handles strings correctly, no false positives inside quoted values).

- `get_container_workspace(folder: Path) -> str`  
  Reads `.devcontainer/devcontainer.json` then `devcontainer.json` (in that order). Parses `workspaceFolder` if present. Falls back to `/workspaces/<folder-basename>`.

- `build_folder_uri(folder: Path) -> str`  
  Hex-encodes the absolute folder path as UTF-8 bytes. Returns `vscode-remote://dev-container+<hex><workspace>`.

- `open_devcontainer(folder: Path) -> None`  
  Resolves `code` from `$PATH`, raises `FileNotFoundError` with a clear message if not found. Calls `code --folder-uri <uri>` via `subprocess.Popen` (non-blocking, no terminal window).

### 2. CLI (`src/code_devcontainer/cli.py`)

Single Typer command. Registered as the `dcode` entry point.

```
dcode [PATH]
```

- `PATH` defaults to the current working directory.
- Validates that `PATH` is an existing directory; exits with a user-friendly error if not.
- Calls `open_devcontainer(folder)`.

### 3. Nautilus Extension (`nautilus/code_devcontainer.py`)

Standalone Python script placed in `/usr/share/nautilus-python/extensions/` by the `.deb`.

- Imports `code_devcontainer.devcontainer` (installed by the same `.deb`).
- Implements `Nautilus.MenuProvider` via `gi.repository.Nautilus`.
- `get_file_items()`: adds "Open in Devcontainer" to the context menu when exactly one directory is selected.
- `get_background_items()`: adds "Open in Devcontainer" to the background menu (right-click on empty space in a folder).
- On activation: converts `file.get_uri()` to a local path via `urllib.parse.unquote(GLib.filename_from_uri(uri))`, then calls `open_devcontainer(path)`.

### 4. Windows (`windows/open-devcontainer.ps1`)

Existing PowerShell script — no changes required.

- Run with no args: installs `HKCU` registry entries for Explorer context menu (no admin required).
- Run with `-Open <path>`: opens the folder as a devcontainer.
- Run with `-Uninstall`: removes registry entries.

---

## `.deb` Package

### `debian/DEBIAN/control`

```
Package: code-devcontainer
Version: <injected by build.sh>
Architecture: all
Depends: python3, python3-nautilus
Maintainer: <author>
Description: Open folders in VS Code devcontainers from Nautilus and the CLI
```

### `debian/build.sh`

Staging layout under `pkg/`:

```
pkg/
├── usr/
│   ├── bin/
│   │   └── dcode                          # wrapper: exec python3 -m code_devcontainer.cli "$@"
│   ├── lib/
│   │   └── python3/
│   │       └── dist-packages/             # pip install --target output (standard Python path)
│   └── share/
│       └── nautilus-python/
│           └── extensions/
│               └── code_devcontainer_nautilus.py
└── DEBIAN/
    └── control
```

Installing to `/usr/lib/python3/dist-packages/` means both the `dcode` wrapper and the Nautilus extension (which runs inside Nautilus's Python interpreter) can `import code_devcontainer` without any `PYTHONPATH` manipulation.

Steps:
1. `uv build` → produces wheel in `dist/`
2. `pip install --target pkg/usr/lib/python3/dist-packages dist/*.whl`
3. Write `pkg/usr/bin/dcode` wrapper: `#!/bin/sh\nexec python3 -m code_devcontainer.cli "$@"`
4. Copy `nautilus/code_devcontainer_nautilus.py` to Nautilus extensions dir
5. Copy and populate `DEBIAN/control` with version from `pyproject.toml`
6. `dpkg-deb --build --root-owner-group pkg code-devcontainer_<version>_all.deb`

---

## GitHub Actions (`release.yml`)

**Trigger:** Manual workflow dispatch with input `bump` (patch | minor | major).

**Job: release** (runs on `ubuntu-latest`, environment: `pypi`)

**Permissions:** `contents: write`, `id-token: write`

**Steps:**

1. Checkout (with `token: ${{ secrets.GITHUB_TOKEN }}`)
2. Install uv
3. `uv version --bump ${{ inputs.bump }}`
4. Capture new version as step output
5. Git commit (`chore: release v<version>`), tag, push
6. `uv build` → wheel + sdist in `dist/`
7. `debian/build.sh` → `.deb` in `dist/`
8. Publish wheel + sdist to PyPI via `pypa/gh-action-pypi-publish`
9. `gh release create v<version> dist/*` — uploads wheel, sdist, and `.deb` as release assets

---

## pyproject.toml Changes

- Rename `name` from `mytool` to `code-devcontainer`
- Rename entry point from `mytool = "mytool.cli:app"` to `dcode = "code_devcontainer.cli:app"`
- Rename source directory from `src/mytool/` to `src/code_devcontainer/`
- Add `python-requires = ">=3.10"` (loosen from 3.13 for broader Linux distro support)
- Dependencies: `typer>=0.12`

---

## Testing

- Unit tests for `strip_jsonc_comments`, `get_container_workspace`, `build_folder_uri` using `tmp_path` fixtures.
- CLI tests using `typer.testing.CliRunner`.
- Nautilus extension is not unit-tested (requires GObject runtime); covered by manual verification notes in README.

---

## Out of Scope

- macOS support
- Support for VS Code forks (Cursor, Codium) — users can set `$VSCODE_BIN` env var if desired (not implemented)
- GUI installer for Windows (the PS1 script is the installer)
