# Dockerised Tests Design

**Date:** 2026-04-17
**Scope:** Two test additions — a Docker-based `.deb` smoke test and extended Pester coverage for `Install-ContextMenu` / `Uninstall-ContextMenu`.

---

## 1. `.deb` Docker Smoke Test

### Goal

Confirm that the built `.deb` package installs cleanly on a stock Debian system, that the `dcode` CLI works post-install, that the Nautilus extension file lands in the correct location, that `python3-nautilus` is pulled in as a declared dependency, and that the extension module actually imports without error.

### Files

**`tests/deb/Dockerfile`**

- Base image: `debian:bookworm`
- `COPY dist/*.deb /tmp/pkg.deb` (build context: project root)
- `RUN apt-get update && apt-get install -y --no-install-recommends /tmp/pkg.deb`
- `COPY tests/deb/test.sh /test.sh`
- `CMD ["/bin/bash", "/test.sh"]`

**`tests/deb/test.sh`**

Four assertions, each failing fast (`set -euo pipefail`):

1. `dcode --help` exits 0
2. `/usr/share/nautilus-python/extensions/code_devcontainer_nautilus.py` exists
3. `dpkg -s python3-nautilus` exits 0 — confirms `Depends:` was satisfied by apt
4. `python3 -c "import gi; gi.require_version('Nautilus', '3.0'); from gi.repository import GObject, Nautilus"` exits 0 — confirms the extension module imports headlessly

### Justfile

```just
test-deb:
    debian/build.sh
    docker build -f tests/deb/Dockerfile -t code-devcontainer-test .
    docker run --rm code-devcontainer-test

test-full: test test-deb
```

`all` (`lint typecheck test`) is unchanged. `test-deb` is opt-in due to Docker requirement and build time. `test-full` runs both.

### CI

New `test-deb` job in `.github/workflows/ci.yml`, runs on `ubuntu-latest` (Docker available by default), gated on the existing `test` job passing.

---

## 2. Pester Install/Uninstall Tests

### Goal

Test `Install-ContextMenu` and `Uninstall-ContextMenu` from `open-devcontainer.ps1` on Linux without a real Windows registry, using Pester mocks.

### Problem: `$env:APPDATA` unset on Linux

The script builds `$InstallDir` and registry key paths from `$env:APPDATA`. On Linux this env var is unset. Fix: add a fallback in the existing top-level `BeforeAll` before dot-sourcing:

```powershell
BeforeAll {
    if (-not $env:APPDATA) { $env:APPDATA = Join-Path $TestDrive 'appdata' }
    . "$PSScriptRoot/open-devcontainer.ps1"
}
```

### New Pester Describes

Added to `windows/open-devcontainer.Tests.ps1`:

**`Describe 'Install-ContextMenu'`**

- Mocks: `New-Item`, `Copy-Item`, `Set-ItemProperty`
- Calls `Install-ContextMenu`
- Asserts:
  - `New-Item` called with path matching `*Directory\shell\OpenInDevcontainer*`
  - `New-Item` called with path matching `*Directory\Background\shell\OpenInDevcontainer*`
  - `Set-ItemProperty` called with value `'Open in Devcontainer'`
  - `Copy-Item` called once (script copied to install dir)

**`Describe 'Uninstall-ContextMenu'`**

- Mocks: `Test-Path` returning `$true`, `Remove-Item`
- Calls `Uninstall-ContextMenu`
- Asserts:
  - `Remove-Item -Recurse -Force` called for both `*Directory\shell\OpenInDevcontainer*` and `*Directory\Background\shell\OpenInDevcontainer*`
  - `Remove-Item -Recurse -Force` called for the install dir

### CI

No changes — the existing `test-powershell` job runs all Pester tests in `windows/` and already covers this.

---

## Summary of Changes

| File | Change |
|------|--------|
| `tests/deb/Dockerfile` | New |
| `tests/deb/test.sh` | New |
| `justfile` | Add `test-deb`, `test-full` recipes |
| `.github/workflows/ci.yml` | Add `test-deb` job |
| `windows/open-devcontainer.Tests.ps1` | Add `BeforeAll` fallback + two new `Describe` blocks |
