---
name: codebase-split
description: Clearer directory/CI/output split between the Python package, Nautilus extension, and Windows shell extension; fixes PyPI publish CI failure caused by .exe in dist/
metadata:
  type: project
---

# Codebase Split & CI Fix

## Problem

Three components share an output directory (`dist/`), causing a concrete CI failure: `pypa/gh-action-pypi-publish` hard-errors on `code-devcontainer-setup.exe` because it only understands `.whl`/`.tar.gz`. The CI job naming also doesn't signal which component a job belongs to.

## Goals

- Each component's build output lives alongside its source.
- `dist/` is Python-only, matching `uv`/PyPI convention; no PyPI publish config changes needed.
- CI job names reflect their component in the GitHub Actions dashboard.
- Single shared version and unified GitHub release (no per-component versioning split).
- Nautilus extension continues to import from the Python package — no self-containment change.

## Output Directory Changes

| Component | Current output | New output |
|-----------|---------------|------------|
| Python wheel + sdist | `dist/` | `dist/` (no change) |
| Debian package | `dist/code-devcontainer_VERSION_all.deb` | `debian/build/code-devcontainer_VERSION_all.deb` |
| Debian staging area | `pkg/` (repo root) | `debian/pkg/` |
| Windows installer | `dist/code-devcontainer-setup.exe` | `windows/build/code-devcontainer-setup.exe` |

## Files to Change

### `debian/build.sh`

- `PKG="$ROOT/pkg"` → `PKG="$ROOT/debian/pkg"`
- `DEB_OUT="$ROOT/dist/code-devcontainer_${VERSION}_all.deb"` → `DEB_OUT="$ROOT/debian/build/code-devcontainer_${VERSION}_all.deb"`
- Add `mkdir -p "$ROOT/debian/build"` before the `dpkg-deb` invocation.

### `.gitignore`

- Remove the specific `pkg/DEBIAN/control`, `pkg/usr/bin/dcode`, `pkg/**` entries at the bottom.
- Add `debian/build/`, `debian/pkg/`, `windows/build/`.

### `.github/workflows/release.yml`

**InnoSetup step** — change the output volume mount:
```
-v "${{ github.workspace }}/dist:/dist"
```
→
```
-v "${{ github.workspace }}/windows/build:/dist"
```
Add `mkdir -p windows/build` before the `docker run`.

**GitHub release step** — collect from all three locations:
```
dist/* debian/build/*.deb windows/build/*.exe
```

**PyPI publish step** — add explicit `packages-dir: dist` to document intent (defensive, no functional change since `dist/` is now Python-only).

### `.github/workflows/ci.yml`

Rename jobs:

| Old name | New name |
|----------|----------|
| `lint` | `python-lint` |
| `typecheck` | `python-typecheck` |
| `test` | `python-test` |
| `test-rust` | `windows-test` |
| `build-windows-dll` | `windows-build` |
| `test-deb` | `deb-test` |

Update the `needs: test` reference in `deb-test` → `needs: python-test`.

## Out of Scope

- Independent versioning per component (single shared version retained).
- Making the Nautilus extension self-contained (still imports from Python package).
- Splitting the release workflow into parallel per-component jobs (the version bump must precede all builds anyway; no parallelism gain).
- Removing the redundant `uv build` call inside `debian/build.sh` (harmless, separate concern).
