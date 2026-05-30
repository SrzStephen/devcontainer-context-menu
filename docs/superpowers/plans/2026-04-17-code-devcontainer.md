# code-devcontainer Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Rename the `mytool` scaffold into a fully functional `code-devcontainer` package with a `dcode` CLI, Nautilus context-menu extension, Debian packaging, and a GitHub Actions release workflow.

**Architecture:** A shared core module (`devcontainer.py`) holds all JSONC parsing, URI construction, and VS Code launching logic; both the `dcode` Typer CLI and the Nautilus GObject extension import from it. Debian packaging stages the wheel plus the Nautilus script under `/usr/lib/python3/dist-packages/` so both consumers find the package at the same path without any `PYTHONPATH` manipulation.

**Tech Stack:** Python ≥ 3.10, Typer ≥ 0.12, uv, dpkg-deb, nautilus-python (gi.repository.Nautilus), GitHub Actions

---

## File Map

| Status | Path | Responsibility |
|--------|------|----------------|
| Modify | `pyproject.toml` | Rename package, entry point, python-requires, coverage config |
| Create | `src/code_devcontainer/__init__.py` | Package marker |
| Create | `src/code_devcontainer/py.typed` | PEP 561 marker |
| Create | `src/code_devcontainer/devcontainer.py` | strip_jsonc_comments, get_container_workspace, build_folder_uri, open_devcontainer |
| Create | `src/code_devcontainer/cli.py` | dcode Typer command |
| Delete | `src/mytool/` | Old scaffold (removed after new package works) |
| Rewrite | `tests/test_devcontainer.py` | Unit tests for all core functions |
| Rewrite | `tests/test_cli.py` | CLI tests via CliRunner |
| Create | `nautilus/code_devcontainer_nautilus.py` | Nautilus MenuProvider extension |
| Move | `windows/open-devcontainer.ps1` | PowerShell script (moved from repo root) |
| Create | `debian/DEBIAN/control` | .deb package metadata template |
| Create | `debian/build.sh` | .deb staging and build script |
| Create | `.github/workflows/release.yml` | Manual version-bump + publish workflow |
| Rewrite | `README.md` | Installation and usage docs |

---

### Task 1: Refactor pyproject.toml and rename source package

**Files:**
- Modify: `pyproject.toml`
- Create: `src/code_devcontainer/__init__.py`
- Create: `src/code_devcontainer/py.typed`
- Delete: `src/mytool/` (entire directory)

- [ ] **Step 1: Overwrite pyproject.toml**

```toml
[build-system]
requires = ["uv_build>=0.10.0,<0.11.0"]
build-backend = "uv_build"

[project]
name = "code-devcontainer"
version = "0.1.0"
description = "Open folders in VS Code devcontainers from Nautilus and the CLI"
authors = [{ name = "", email = "" }]
readme = "README.md"
requires-python = ">=3.10"
dependencies = [
    "typer>=0.12",
]

[project.scripts]
dcode = "code_devcontainer.cli:app"

[dependency-groups]
dev = [
    "pytest>=8",
    "pytest-cov",
    "pytest-mock",
    "pytest-asyncio",
    "ruff",
    "ty",
]

[tool.uv]
package = true
exclude-newer = "3d"

[tool.pytest.ini_options]
testpaths = ["tests"]
addopts = "--cov=code_devcontainer --cov-report=term-missing --cov-report=xml"
asyncio_mode = "auto"

[tool.coverage.run]
branch = true
source = ["code_devcontainer"]

[tool.coverage.report]
show_missing = true

[tool.ruff]
line-length = 88

[tool.ruff.lint]
select = ["E", "F", "I", "UP", "B", "SIM"]

[tool.ruff.lint.per-file-ignores]
"tests/**" = ["S101"]
```

- [ ] **Step 2: Create src/code_devcontainer/__init__.py**

```python
```

(Empty file — the package marker is all that is needed here.)

- [ ] **Step 3: Create src/code_devcontainer/py.typed**

Empty file. Run: `touch src/code_devcontainer/py.typed`

- [ ] **Step 4: Remove old mytool package**

```bash
rm -rf src/mytool
```

- [ ] **Step 5: Reinstall the package so uv picks up the rename**

```bash
uv sync
```

Expected: resolves without error; `uv run dcode --help` is not yet useful (cli.py doesn't exist yet) but `uv sync` must succeed.

- [ ] **Step 6: Commit**

```bash
git add pyproject.toml src/code_devcontainer/ uv.lock
git rm -r src/mytool/
git commit -m "refactor: rename package from mytool to code_devcontainer"
```

---

### Task 2: Write failing tests for strip_jsonc_comments

**Files:**
- Create: `tests/test_devcontainer.py`

- [ ] **Step 1: Write the failing tests**

```python
"""Tests for core devcontainer module."""

import json
import pytest
from code_devcontainer.devcontainer import (
    build_folder_uri,
    get_container_workspace,
    strip_jsonc_comments,
)


# ── strip_jsonc_comments ──────────────────────────────────────────────────────

def test_strip_jsonc_plain_json():
    assert strip_jsonc_comments('{"a": 1}') == '{"a": 1}'


def test_strip_jsonc_line_comment():
    result = strip_jsonc_comments('// comment\n{"a": 1}')
    assert result == '\n{"a": 1}'


def test_strip_jsonc_block_comment():
    result = strip_jsonc_comments('/* comment */{"a": 1}')
    assert result == '{"a": 1}'


def test_strip_jsonc_inline_line_comment():
    result = strip_jsonc_comments('{"a": 1} // trailing')
    assert result == '{"a": 1} '


def test_strip_jsonc_url_in_string_not_stripped():
    text = '{"url": "http://example.com"}'
    assert strip_jsonc_comments(text) == text


def test_strip_jsonc_block_comment_markers_in_string_not_stripped():
    text = '{"key": "/* not a comment */"}'
    assert strip_jsonc_comments(text) == text


def test_strip_jsonc_escaped_quote_in_string():
    text = r'{"key": "value \"quoted\""}'
    assert strip_jsonc_comments(text) == text


def test_strip_jsonc_result_is_valid_json():
    text = '// header\n{"name": "test" /* , "unused": 1 */}'
    parsed = json.loads(strip_jsonc_comments(text))
    assert parsed == {"name": "test"}
```

- [ ] **Step 2: Run tests to confirm they fail (module not found)**

```bash
uv run pytest tests/test_devcontainer.py -v --no-cov
```

Expected: `ModuleNotFoundError: No module named 'code_devcontainer.devcontainer'`

---

### Task 3: Implement strip_jsonc_comments (and stub devcontainer.py)

**Files:**
- Create: `src/code_devcontainer/devcontainer.py`

- [ ] **Step 1: Create devcontainer.py with strip_jsonc_comments**

```python
"""Core devcontainer operations."""

from __future__ import annotations

import json
import shutil
import subprocess
from pathlib import Path


def strip_jsonc_comments(text: str) -> str:
    result: list[str] = []
    i = 0
    in_string = False
    while i < len(text):
        c = text[i]
        if in_string:
            if c == "\\" and i + 1 < len(text):
                result.append(c)
                result.append(text[i + 1])
                i += 2
                continue
            if c == '"':
                in_string = False
            result.append(c)
        else:
            if c == '"':
                in_string = True
                result.append(c)
            elif c == "/" and i + 1 < len(text) and text[i + 1] == "/":
                while i < len(text) and text[i] != "\n":
                    i += 1
                continue
            elif c == "/" and i + 1 < len(text) and text[i + 1] == "*":
                i += 2
                while i + 1 < len(text) and not (
                    text[i] == "*" and text[i + 1] == "/"
                ):
                    i += 1
                i += 2
                continue
            else:
                result.append(c)
        i += 1
    return "".join(result)


def get_container_workspace(folder: Path) -> str:
    raise NotImplementedError


def build_folder_uri(folder: Path) -> str:
    raise NotImplementedError


def open_devcontainer(folder: Path) -> None:
    raise NotImplementedError
```

- [ ] **Step 2: Run strip_jsonc_comments tests**

```bash
uv run pytest tests/test_devcontainer.py -k "strip_jsonc" -v --no-cov
```

Expected: all 8 `strip_jsonc` tests PASS.

- [ ] **Step 3: Commit**

```bash
git add src/code_devcontainer/devcontainer.py tests/test_devcontainer.py
git commit -m "feat: implement strip_jsonc_comments with tests"
```

---

### Task 4: Write failing tests for get_container_workspace and build_folder_uri

**Files:**
- Modify: `tests/test_devcontainer.py` (append)

- [ ] **Step 1: Append workspace and URI tests to tests/test_devcontainer.py**

```python
# ── get_container_workspace ───────────────────────────────────────────────────

def test_workspace_no_config(tmp_path):
    assert get_container_workspace(tmp_path) == f"/workspaces/{tmp_path.name}"


def test_workspace_from_devcontainer_subdir(tmp_path):
    dc = tmp_path / ".devcontainer"
    dc.mkdir()
    (dc / "devcontainer.json").write_text('{"workspaceFolder": "/app"}')
    assert get_container_workspace(tmp_path) == "/app"


def test_workspace_from_root_json(tmp_path):
    (tmp_path / "devcontainer.json").write_text('{"workspaceFolder": "/myapp"}')
    assert get_container_workspace(tmp_path) == "/myapp"


def test_workspace_prefers_subdir_over_root(tmp_path):
    dc = tmp_path / ".devcontainer"
    dc.mkdir()
    (dc / "devcontainer.json").write_text('{"workspaceFolder": "/subdir"}')
    (tmp_path / "devcontainer.json").write_text('{"workspaceFolder": "/root"}')
    assert get_container_workspace(tmp_path) == "/subdir"


def test_workspace_no_workspace_folder_key(tmp_path):
    (tmp_path / "devcontainer.json").write_text('{"name": "mydev"}')
    assert get_container_workspace(tmp_path) == f"/workspaces/{tmp_path.name}"


def test_workspace_jsonc_comments_parsed(tmp_path):
    dc = tmp_path / ".devcontainer"
    dc.mkdir()
    (dc / "devcontainer.json").write_text('// header\n{"workspaceFolder": "/app"}')
    assert get_container_workspace(tmp_path) == "/app"


def test_workspace_malformed_json_falls_back(tmp_path):
    (tmp_path / "devcontainer.json").write_text("{not valid json")
    assert get_container_workspace(tmp_path) == f"/workspaces/{tmp_path.name}"


# ── build_folder_uri ──────────────────────────────────────────────────────────

def test_build_folder_uri_format(tmp_path):
    uri = build_folder_uri(tmp_path)
    abs_path = str(tmp_path.resolve())
    expected_hex = abs_path.encode("utf-8").hex()
    assert uri == f"vscode-remote://dev-container+{expected_hex}/workspaces/{tmp_path.name}"


def test_build_folder_uri_uses_workspace_folder(tmp_path):
    (tmp_path / "devcontainer.json").write_text('{"workspaceFolder": "/custom"}')
    uri = build_folder_uri(tmp_path)
    assert uri.endswith("/custom")
```

- [ ] **Step 2: Run new tests to confirm they fail**

```bash
uv run pytest tests/test_devcontainer.py -k "workspace or uri" -v --no-cov
```

Expected: FAIL with `NotImplementedError` for all new tests.

---

### Task 5: Implement get_container_workspace and build_folder_uri

**Files:**
- Modify: `src/code_devcontainer/devcontainer.py`

- [ ] **Step 1: Replace the NotImplementedError stubs in devcontainer.py**

Replace:
```python
def get_container_workspace(folder: Path) -> str:
    raise NotImplementedError


def build_folder_uri(folder: Path) -> str:
    raise NotImplementedError
```

With:
```python
def get_container_workspace(folder: Path) -> str:
    candidates = [
        folder / ".devcontainer" / "devcontainer.json",
        folder / "devcontainer.json",
    ]
    for path in candidates:
        if not path.exists():
            continue
        try:
            raw = path.read_text(encoding="utf-8")
            data = json.loads(strip_jsonc_comments(raw))
            if "workspaceFolder" in data:
                return data["workspaceFolder"]
        except (json.JSONDecodeError, OSError):
            pass
        break  # found a file but no workspaceFolder key — stop searching
    return f"/workspaces/{folder.name}"


def build_folder_uri(folder: Path) -> str:
    hex_path = str(folder.resolve()).encode("utf-8").hex()
    workspace = get_container_workspace(folder)
    return f"vscode-remote://dev-container+{hex_path}{workspace}"
```

- [ ] **Step 2: Run all devcontainer tests so far**

```bash
uv run pytest tests/test_devcontainer.py -v --no-cov
```

Expected: all tests PASS (open_devcontainer tests not yet written).

- [ ] **Step 3: Commit**

```bash
git add src/code_devcontainer/devcontainer.py tests/test_devcontainer.py
git commit -m "feat: implement get_container_workspace and build_folder_uri with tests"
```

---

### Task 6: Write failing tests for open_devcontainer and implement it

**Files:**
- Modify: `tests/test_devcontainer.py` (append)
- Modify: `src/code_devcontainer/devcontainer.py`

- [ ] **Step 1: Append open_devcontainer tests**

```python
# ── open_devcontainer ─────────────────────────────────────────────────────────

from unittest.mock import patch, MagicMock


def test_open_devcontainer_raises_if_no_code(tmp_path):
    with patch("code_devcontainer.devcontainer.shutil.which", return_value=None):
        with pytest.raises(FileNotFoundError, match="code.*not found"):
            open_devcontainer(tmp_path)


def test_open_devcontainer_calls_popen(tmp_path):
    with patch(
        "code_devcontainer.devcontainer.shutil.which", return_value="/usr/bin/code"
    ), patch("code_devcontainer.devcontainer.subprocess.Popen") as mock_popen:
        open_devcontainer(tmp_path)

    mock_popen.assert_called_once()
    args = mock_popen.call_args[0][0]
    assert args[0] == "/usr/bin/code"
    assert args[1] == "--folder-uri"
    assert args[2].startswith("vscode-remote://dev-container+")
```

- [ ] **Step 2: Run the new tests to confirm they fail**

```bash
uv run pytest tests/test_devcontainer.py -k "open_devcontainer" -v --no-cov
```

Expected: FAIL with `NotImplementedError`.

- [ ] **Step 3: Replace the open_devcontainer stub in devcontainer.py**

Replace:
```python
def open_devcontainer(folder: Path) -> None:
    raise NotImplementedError
```

With:
```python
def open_devcontainer(folder: Path) -> None:
    code = shutil.which("code")
    if code is None:
        raise FileNotFoundError(
            "VS Code 'code' command not found in PATH. "
            "Install VS Code and ensure 'code' is in your PATH."
        )
    uri = build_folder_uri(folder)
    subprocess.Popen([code, "--folder-uri", uri])
```

- [ ] **Step 4: Run full devcontainer test suite**

```bash
uv run pytest tests/test_devcontainer.py -v --no-cov
```

Expected: all tests PASS.

- [ ] **Step 5: Commit**

```bash
git add src/code_devcontainer/devcontainer.py tests/test_devcontainer.py
git commit -m "feat: implement open_devcontainer with tests"
```

---

### Task 7: Write failing CLI tests and implement the CLI

**Files:**
- Rewrite: `tests/test_cli.py`
- Create: `src/code_devcontainer/cli.py`

- [ ] **Step 1: Rewrite tests/test_cli.py**

```python
"""Tests for the dcode CLI."""

from pathlib import Path
from unittest.mock import patch

from typer.testing import CliRunner

from code_devcontainer.cli import app

runner = CliRunner()


def test_dcode_explicit_path_calls_open(tmp_path):
    with patch("code_devcontainer.cli.open_devcontainer") as mock_open:
        result = runner.invoke(app, [str(tmp_path)])
    assert result.exit_code == 0
    mock_open.assert_called_once_with(tmp_path)


def test_dcode_nonexistent_path_exits_1():
    result = runner.invoke(app, ["/nonexistent/path/xyz123"])
    assert result.exit_code == 1
    assert "not an existing directory" in result.output


def test_dcode_file_path_exits_1(tmp_path):
    f = tmp_path / "file.txt"
    f.write_text("x")
    result = runner.invoke(app, [str(f)])
    assert result.exit_code == 1
    assert "not an existing directory" in result.output


def test_dcode_default_uses_cwd(tmp_path, monkeypatch):
    monkeypatch.chdir(tmp_path)
    with patch("code_devcontainer.cli.open_devcontainer") as mock_open:
        result = runner.invoke(app, [])
    assert result.exit_code == 0
    mock_open.assert_called_once()
    called_path: Path = mock_open.call_args[0][0]
    assert called_path.resolve() == tmp_path.resolve()
```

- [ ] **Step 2: Run tests to confirm they fail**

```bash
uv run pytest tests/test_cli.py -v --no-cov
```

Expected: FAIL with `ModuleNotFoundError: No module named 'code_devcontainer.cli'`

- [ ] **Step 3: Create src/code_devcontainer/cli.py**

```python
"""CLI entrypoint — dcode command."""

from __future__ import annotations

from pathlib import Path

import typer

from code_devcontainer.devcontainer import open_devcontainer

app = typer.Typer(help="Open a folder in a VS Code devcontainer.")


@app.command()
def main(
    path: Path = typer.Argument(
        default=None,
        help="Folder to open. Defaults to the current directory.",
    ),
) -> None:
    folder = path if path is not None else Path.cwd()
    if not folder.is_dir():
        typer.echo(f"Error: '{folder}' is not an existing directory.")
        raise typer.Exit(code=1)
    open_devcontainer(folder)


if __name__ == "__main__":
    app()
```

- [ ] **Step 4: Run CLI tests**

```bash
uv run pytest tests/test_cli.py -v --no-cov
```

Expected: all 4 tests PASS.

- [ ] **Step 5: Run full test suite with coverage**

```bash
uv run pytest
```

Expected: all tests PASS; coverage reported for `code_devcontainer`.

- [ ] **Step 6: Lint and typecheck**

```bash
just lint && just typecheck
```

Expected: no errors.

- [ ] **Step 7: Commit**

```bash
git add src/code_devcontainer/cli.py tests/test_cli.py
git commit -m "feat: implement dcode CLI with tests"
```

---

### Task 8: Move PowerShell script to windows/

**Files:**
- Create: `windows/open-devcontainer.ps1` (move from repo root)
- Delete: `open-devcontainer.ps1` (root)

- [ ] **Step 1: Move the file**

```bash
mkdir -p windows
mv open-devcontainer.ps1 windows/open-devcontainer.ps1
```

- [ ] **Step 2: Commit**

```bash
git add windows/open-devcontainer.ps1
git rm open-devcontainer.ps1
git commit -m "chore: move PowerShell script to windows/"
```

---

### Task 9: Create Nautilus extension

**Files:**
- Create: `nautilus/code_devcontainer_nautilus.py`

- [ ] **Step 1: Create nautilus/code_devcontainer_nautilus.py**

```python
"""Nautilus extension — adds 'Open in Devcontainer' to the context menu."""

from __future__ import annotations

import urllib.parse
from pathlib import Path

import gi

gi.require_version("Nautilus", "3.0")
gi.require_version("GLib", "2.0")

from gi.repository import GLib, GObject, Nautilus  # noqa: E402

from code_devcontainer.devcontainer import open_devcontainer  # noqa: E402

_LABEL = "Open in Devcontainer"
_TIP = "Open this folder in a VS Code devcontainer"


class DevcontainerMenuProvider(GObject.GObject, Nautilus.MenuProvider):
    def _open(self, _menu: Nautilus.MenuItem, uri: str) -> None:
        local_path = urllib.parse.unquote(GLib.filename_from_uri(uri)[0])
        open_devcontainer(Path(local_path))

    def get_file_items(
        self, files: list[Nautilus.FileInfo]
    ) -> list[Nautilus.MenuItem]:
        if len(files) != 1 or files[0].get_file_type() != Nautilus.FileType.DIRECTORY:
            return []
        uri = files[0].get_uri()
        item = Nautilus.MenuItem(
            name="DevcontainerMenuProvider::open",
            label=_LABEL,
            tip=_TIP,
        )
        item.connect("activate", self._open, uri)
        return [item]

    def get_background_items(
        self, current_folder: Nautilus.FileInfo
    ) -> list[Nautilus.MenuItem]:
        uri = current_folder.get_uri()
        item = Nautilus.MenuItem(
            name="DevcontainerMenuProvider::open_bg",
            label=_LABEL,
            tip=_TIP,
        )
        item.connect("activate", self._open, uri)
        return [item]
```

- [ ] **Step 2: Commit**

```bash
git add nautilus/code_devcontainer_nautilus.py
git commit -m "feat: add Nautilus context-menu extension"
```

---

### Task 10: Create Debian packaging

**Files:**
- Create: `debian/DEBIAN/control`
- Create: `debian/build.sh`

- [ ] **Step 1: Create debian/DEBIAN/control**

```
Package: code-devcontainer
Version: <version>
Architecture: all
Depends: python3, python3-nautilus
Maintainer: Stephen Mott <stephen@mott.email>
Description: Open folders in VS Code devcontainers from Nautilus and the CLI
```

The string `<version>` is a literal placeholder replaced by `build.sh` via `sed`.

- [ ] **Step 2: Create debian/build.sh**

```bash
#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

VERSION=$(python3 - <<'EOF'
import tomllib, pathlib
d = tomllib.load(open("pyproject.toml", "rb"))
print(d["project"]["version"])
EOF
)

PKG="$ROOT/pkg"
DEB_OUT="$ROOT/dist/code-devcontainer_${VERSION}_all.deb"

# Clean staging area
rm -rf "$PKG"

# Directory structure
mkdir -p \
  "$PKG/DEBIAN" \
  "$PKG/usr/bin" \
  "$PKG/usr/lib/python3/dist-packages" \
  "$PKG/usr/share/nautilus-python/extensions"

# Build wheel and install into staging
uv build
pip install --target "$PKG/usr/lib/python3/dist-packages" dist/code_devcontainer-"${VERSION}"-*.whl

# dcode wrapper
cat > "$PKG/usr/bin/dcode" << 'WRAPPER'
#!/bin/sh
exec python3 -m code_devcontainer.cli "$@"
WRAPPER
chmod 0755 "$PKG/usr/bin/dcode"

# Nautilus extension
cp "$ROOT/nautilus/code_devcontainer_nautilus.py" \
   "$PKG/usr/share/nautilus-python/extensions/"

# DEBIAN/control with version substituted
sed "s/<version>/$VERSION/" "$ROOT/debian/DEBIAN/control" > "$PKG/DEBIAN/control"

# Build the .deb
mkdir -p "$ROOT/dist"
dpkg-deb --build --root-owner-group "$PKG" "$DEB_OUT"
echo "Built: $DEB_OUT"
```

- [ ] **Step 3: Make build.sh executable**

```bash
chmod +x debian/build.sh
```

- [ ] **Step 4: Commit**

```bash
git add debian/
git commit -m "feat: add Debian packaging (build.sh + control)"
```

---

### Task 11: Create GitHub Actions release workflow

**Files:**
- Create: `.github/workflows/release.yml`

- [ ] **Step 1: Create .github/workflows/release.yml**

```yaml
name: Release

on:
  workflow_dispatch:
    inputs:
      bump:
        description: "Version bump type"
        required: true
        type: choice
        options: [patch, minor, major]

permissions:
  contents: write
  id-token: write

jobs:
  release:
    runs-on: ubuntu-latest
    environment: pypi
    steps:
      - uses: actions/checkout@v4
        with:
          token: ${{ secrets.GITHUB_TOKEN }}

      - uses: astral-sh/setup-uv@v5

      - name: Bump version
        run: uv version --bump ${{ inputs.bump }}

      - name: Get new version
        id: version
        run: echo "version=$(uv version --short)" >> "$GITHUB_OUTPUT"

      - name: Commit, tag, push
        run: |
          git config user.name "github-actions[bot]"
          git config user.email "github-actions[bot]@users.noreply.github.com"
          git add pyproject.toml
          git commit -m "chore: release v${{ steps.version.outputs.version }}"
          git tag "v${{ steps.version.outputs.version }}"
          git push --follow-tags

      - name: Build wheel and sdist
        run: uv build

      - name: Build .deb
        run: debian/build.sh

      - name: Publish to PyPI
        uses: pypa/gh-action-pypi-publish@release/v1

      - name: Create GitHub release
        env:
          GH_TOKEN: ${{ secrets.GITHUB_TOKEN }}
        run: |
          gh release create "v${{ steps.version.outputs.version }}" dist/* \
            --title "v${{ steps.version.outputs.version }}" \
            --generate-notes
```

- [ ] **Step 2: Commit**

```bash
git add .github/
git commit -m "ci: add release workflow (workflow_dispatch + PyPI + deb)"
```

---

### Task 12: Update README

**Files:**
- Rewrite: `README.md`

- [ ] **Step 1: Overwrite README.md**

```markdown
# code-devcontainer

Open any folder as a VS Code devcontainer — from a context menu or the terminal.

## Install

```sh
pip install code-devcontainer
# or, using uvx (no install needed):
uvx code-devcontainer <path>
```

## CLI

```sh
dcode              # opens the current directory
dcode ~/my-project # opens the specified directory
```

`devcontainer.json` is resolved in this order:
1. `.devcontainer/devcontainer.json`
2. `devcontainer.json`

`workspaceFolder` is read from the config; otherwise defaults to `/workspaces/<folder-name>`.

## Linux — Nautilus context menu

Install the `.deb` from the [latest GitHub release](../../releases/latest):

```sh
sudo dpkg -i code-devcontainer_*_all.deb
```

Then restart Nautilus:

```sh
nautilus -q
```

Right-click any folder (or the background of an open folder) and choose **Open in Devcontainer**.

## Windows — Explorer context menu

```powershell
.\windows\open-devcontainer.ps1          # install context menu entry
.\windows\open-devcontainer.ps1 -Uninstall  # remove it
```

No admin rights required. The script adds an `HKCU` registry entry.

## Development

```sh
uv sync
just test        # run tests with coverage
just lint        # ruff check + format
just typecheck   # ty check
```

## Release

Trigger the **Release** workflow in GitHub Actions and choose `patch`, `minor`, or `major`.
This bumps the version, publishes to PyPI, builds a `.deb`, and creates a GitHub release with all assets attached.
```

- [ ] **Step 2: Commit**

```bash
git add README.md
git commit -m "docs: update README for code-devcontainer"
```

---

## Self-Review

**Spec coverage check:**

| Spec requirement | Task |
|---|---|
| `strip_jsonc_comments` char-by-char parser, no false positives in strings | Tasks 2–3 |
| `get_container_workspace` — reads both candidate paths, fallback | Tasks 4–5 |
| `build_folder_uri` — hex-encode UTF-8, vscode-remote URI | Tasks 4–5 |
| `open_devcontainer` — shutil.which, FileNotFoundError, Popen non-blocking | Task 6 |
| `dcode [PATH]` CLI, defaults to CWD, validates directory | Task 7 |
| Nautilus MenuProvider — file items + background items | Task 9 |
| Windows PS1 moved to `windows/` | Task 8 |
| `debian/DEBIAN/control` + `debian/build.sh` staging layout | Task 10 |
| `release.yml` — workflow_dispatch, bump, tag, PyPI, gh release | Task 11 |
| pyproject.toml renamed, entry point `dcode`, python ≥ 3.10 | Task 1 |
| README | Task 12 |

**Placeholder scan:** No TBD/TODO found. All code steps show complete implementations.

**Type consistency:**
- `open_devcontainer` takes `Path` in Task 6 — called with `Path` in CLI (Task 7) ✓
- `build_folder_uri(folder: Path)` — called in `open_devcontainer` ✓
- `get_container_workspace(folder: Path)` — called in `build_folder_uri` ✓
- Nautilus `_open` calls `open_devcontainer(Path(local_path))` ✓
