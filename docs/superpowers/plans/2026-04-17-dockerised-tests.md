# Dockerised Tests Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add a Docker-based `.deb` smoke test and extended Pester coverage for `Install-ContextMenu` / `Uninstall-ContextMenu`.

**Architecture:** Two independent additions — a `tests/deb/` Docker smoke test that installs the built `.deb` on a stock Debian image and validates the result, plus two new `Describe` blocks in the existing Pester test file for the Windows context-menu install/uninstall functions.

**Tech Stack:** Docker (Debian Bookworm), Bash (`set -euo pipefail`), Pester (PowerShell), GitHub Actions, `just`

---

## File Map

| File | Action | Responsibility |
|------|--------|---------------|
| `tests/deb/test.sh` | Create | 4 smoke assertions run inside the container |
| `tests/deb/Dockerfile` | Create | Build image from `debian:bookworm`, install `.deb`, run `test.sh` |
| `justfile` | Modify | Add `test-deb` and `test-full` recipes |
| `.github/workflows/ci.yml` | Modify | Add `test-deb` job gated on `test` |
| `windows/open-devcontainer.Tests.ps1` | Modify | Fix `BeforeAll` + add `Install-ContextMenu` and `Uninstall-ContextMenu` describes |

---

### Task 1: Create `tests/deb/test.sh`

**Files:**
- Create: `tests/deb/test.sh`

- [ ] **Step 1: Write `test.sh`**

```bash
#!/usr/bin/env bash
set -euo pipefail

# 1. CLI is on PATH and exits 0
dcode --help

# 2. Extension file was installed to the expected location
test -f /usr/share/nautilus-python/extensions/code_devcontainer_nautilus.py

# 3. apt satisfied the python3-nautilus Depends: declaration
dpkg -s python3-nautilus

# 4. Extension module imports headlessly
python3 -c "
import gi
gi.require_version('Nautilus', '3.0')
from gi.repository import GObject, Nautilus
"

echo "All checks passed."
```

- [ ] **Step 2: Make it executable**

```bash
chmod +x tests/deb/test.sh
```

---

### Task 2: Create `tests/deb/Dockerfile`

**Files:**
- Create: `tests/deb/Dockerfile`

- [ ] **Step 1: Write the Dockerfile**

```dockerfile
FROM debian:bookworm

COPY dist/*.deb /tmp/pkg.deb
RUN apt-get update && apt-get install -y --no-install-recommends /tmp/pkg.deb

COPY tests/deb/test.sh /test.sh
CMD ["/bin/bash", "/test.sh"]
```

> Build context must be the project root (not `tests/deb/`) so both `dist/*.deb` and `tests/deb/test.sh` are accessible.

---

### Task 3: Update `justfile`

**Files:**
- Modify: `justfile`

- [ ] **Step 1: Add `test-deb` and `test-full` recipes**

Add after the existing `test-windows` recipe:

```just
test-deb:
    debian/build.sh
    docker build -f tests/deb/Dockerfile -t code-devcontainer-test .
    docker run --rm code-devcontainer-test

test-full: test test-deb
```

- [ ] **Step 2: Verify the recipes parse**

```bash
just --list
```

Expected: `test-deb` and `test-full` appear in the list.

- [ ] **Step 3: Commit**

```bash
git add tests/deb/test.sh tests/deb/Dockerfile justfile
git commit -m "feat: add deb smoke test (Dockerfile + test.sh + justfile recipes)"
```

---

### Task 4: Add `test-deb` CI job

**Files:**
- Modify: `.github/workflows/ci.yml`

- [ ] **Step 1: Add the job**

Append to `.github/workflows/ci.yml` after the `test-powershell` job:

```yaml
  test-deb:
    runs-on: ubuntu-latest
    needs: test
    steps:
      - uses: actions/checkout@v4
      - uses: astral-sh/setup-uv@v5
      - run: bash debian/build.sh
      - run: docker build -f tests/deb/Dockerfile -t code-devcontainer-test .
      - run: docker run --rm code-devcontainer-test
```

- [ ] **Step 2: Commit**

```bash
git add .github/workflows/ci.yml
git commit -m "ci: add test-deb job gated on test"
```

---

### Task 5: Fix `BeforeAll` and add `Install-ContextMenu` Pester tests

**Files:**
- Modify: `windows/open-devcontainer.Tests.ps1`

- [ ] **Step 1: Fix `BeforeAll` to set `$env:APPDATA` fallback on Linux**

Replace the existing `BeforeAll` block at the top of `windows/open-devcontainer.Tests.ps1`:

```powershell
BeforeAll {
    if (-not $env:APPDATA) { $env:APPDATA = Join-Path $TestDrive 'appdata' }
    . "$PSScriptRoot/open-devcontainer.ps1"
}
```

- [ ] **Step 2: Run existing tests to confirm they still pass**

```bash
pwsh -Command "Invoke-Pester windows/ -Output Detailed -PassThru | ForEach-Object { if (\$_.FailedCount -gt 0) { exit 1 } }"
```

Expected: all existing tests pass (APPDATA fix is backward-compatible).

- [ ] **Step 3: Add `Describe 'Install-ContextMenu'` block**

Append after the `Describe 'Open-InDevcontainer'` block:

```powershell
Describe 'Install-ContextMenu' {
    BeforeEach {
        Mock New-Item { }
        Mock Copy-Item { }
        Mock Set-ItemProperty { }
        Mock Write-Host { }
        Install-ContextMenu
    }

    It 'creates Directory\shell registry key' {
        Should -Invoke New-Item -ParameterFilter {
            $Path -like '*Directory\shell\OpenInDevcontainer*'
        }
    }

    It 'creates Directory\Background\shell registry key' {
        Should -Invoke New-Item -ParameterFilter {
            $Path -like '*Directory\Background\shell\OpenInDevcontainer*'
        }
    }

    It 'sets menu label to Open in Devcontainer' {
        Should -Invoke Set-ItemProperty -ParameterFilter {
            $Value -eq 'Open in Devcontainer'
        }
    }

    It 'copies script to install directory' {
        Should -Invoke Copy-Item -Times 1
    }
}
```

- [ ] **Step 4: Run tests to verify the new block passes**

```bash
pwsh -Command "Invoke-Pester windows/ -Output Detailed -PassThru | ForEach-Object { if (\$_.FailedCount -gt 0) { exit 1 } }"
```

Expected: all tests pass including the 4 new `Install-ContextMenu` tests.

---

### Task 6: Add `Uninstall-ContextMenu` Pester tests and commit

**Files:**
- Modify: `windows/open-devcontainer.Tests.ps1`

- [ ] **Step 1: Add `Describe 'Uninstall-ContextMenu'` block**

Append after the `Describe 'Install-ContextMenu'` block:

```powershell
Describe 'Uninstall-ContextMenu' {
    BeforeEach {
        Mock Test-Path { $true }
        Mock Remove-Item { }
        Mock Write-Host { }
        Uninstall-ContextMenu
    }

    It 'removes Directory\shell registry key' {
        Should -Invoke Remove-Item -ParameterFilter {
            $Path -like '*Directory\shell\OpenInDevcontainer*' -and $Recurse
        }
    }

    It 'removes Directory\Background\shell registry key' {
        Should -Invoke Remove-Item -ParameterFilter {
            $Path -like '*Directory\Background\shell\OpenInDevcontainer*' -and $Recurse
        }
    }

    It 'removes install directory' {
        Should -Invoke Remove-Item -ParameterFilter {
            $Path -like '*appdata*' -and $Recurse
        }
    }
}
```

- [ ] **Step 2: Run all Pester tests**

```bash
pwsh -Command "Invoke-Pester windows/ -Output Detailed -PassThru | ForEach-Object { if (\$_.FailedCount -gt 0) { exit 1 } }"
```

Expected: all tests pass including the 3 new `Uninstall-ContextMenu` tests.

- [ ] **Step 3: Commit**

```bash
git add windows/open-devcontainer.Tests.ps1
git commit -m "test: add Pester tests for Install-ContextMenu and Uninstall-ContextMenu"
```

---

## Self-Review Against Spec

| Spec requirement | Task |
|-----------------|------|
| `tests/deb/Dockerfile` with `debian:bookworm`, COPY `.deb`, install, COPY `test.sh`, CMD | Task 2 |
| `tests/deb/test.sh` — 4 assertions, `set -euo pipefail` | Task 1 |
| `just test-deb` recipe (build.sh → docker build → docker run) | Task 3 |
| `just test-full: test test-deb` | Task 3 |
| `all` unchanged | Task 3 (not touched) |
| `test-deb` CI job on `ubuntu-latest`, gated on `test` | Task 4 |
| `BeforeAll` APPDATA fallback | Task 5 |
| `Describe 'Install-ContextMenu'` — 4 assertions | Task 5 |
| `Describe 'Uninstall-ContextMenu'` — 3 assertions | Task 6 |
| Existing `test-powershell` CI job unchanged | Tasks 5-6 (not touched) |
