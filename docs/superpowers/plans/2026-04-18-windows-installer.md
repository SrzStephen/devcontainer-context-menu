# Windows Installer Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add an Inno Setup Windows installer (`.exe`) and stage `open-devcontainer.ps1` as release assets alongside the existing wheel, sdist, and `.deb`.

**Architecture:** A new `windows/installer.iss` Inno Setup script mirrors the registry keys written by `open-devcontainer.ps1`; a Docker-based build step in `release.yml` cross-compiles it on Linux; a `justfile` recipe enables local testing.

**Tech Stack:** Inno Setup 6 (via `amake/innosetup` Docker image), GitHub Actions, just

---

### Task 1: Create `windows/installer.iss`

**Files:**
- Create: `windows/installer.iss`

The script version is injected at compile time via `/DAppVersion=`. The `[Files]` section copies `open-devcontainer.ps1` into `{userappdata}\OpenInDevcontainer\`. The `[Registry]` section writes four HKCU keys that mirror what `Install-ContextMenu` in `open-devcontainer.ps1` writes. `PrivilegesRequired=lowest` means no admin dialog appears.

- [ ] **Step 1: Create `windows/installer.iss`**

```iss
[Setup]
AppName=Open in Devcontainer
AppVersion={#AppVersion}
AppPublisher=code-devcontainer
PrivilegesRequired=lowest
DefaultDirName={userappdata}\OpenInDevcontainer
DisableProgramGroupPage=yes
DisableDirPage=yes
OutputDir=/dist
OutputBaseFilename=code-devcontainer-setup

[Files]
Source: "open-devcontainer.ps1"; DestDir: "{userappdata}\OpenInDevcontainer"; Flags: ignoreversion

[Registry]
Root: HKCU; Subkey: "Software\Classes\Directory\shell\OpenInDevcontainer"; ValueType: string; ValueName: ""; ValueData: "Open in Devcontainer"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Directory\shell\OpenInDevcontainer"; ValueType: string; ValueName: "Icon"; ValueData: "C:\Program Files\Microsoft VS Code\Code.exe,0"
Root: HKCU; Subkey: "Software\Classes\Directory\shell\OpenInDevcontainer\command"; ValueType: string; ValueName: ""; ValueData: "powershell.exe -WindowStyle Hidden -NonInteractive -File ""{userappdata}\OpenInDevcontainer\open-devcontainer.ps1"" -Open ""%1"""
Root: HKCU; Subkey: "Software\Classes\Directory\Background\shell\OpenInDevcontainer"; ValueType: string; ValueName: ""; ValueData: "Open in Devcontainer"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Directory\Background\shell\OpenInDevcontainer"; ValueType: string; ValueName: "Icon"; ValueData: "C:\Program Files\Microsoft VS Code\Code.exe,0"
Root: HKCU; Subkey: "Software\Classes\Directory\Background\shell\OpenInDevcontainer\command"; ValueType: string; ValueName: ""; ValueData: "powershell.exe -WindowStyle Hidden -NonInteractive -File ""{userappdata}\OpenInDevcontainer\open-devcontainer.ps1"" -Open ""%V"""

[UninstallDelete]
Type: filesandordirs; Name: "{userappdata}\OpenInDevcontainer"
```

- [ ] **Step 2: Commit**

```bash
git add windows/installer.iss
git commit -m "feat: add Inno Setup installer script"
```

---

### Task 2: Add `build-windows` recipe to `justfile` and verify the build

**Files:**
- Modify: `justfile`

- [ ] **Step 1: Add `build-windows` recipe**

In `justfile`, append after the `setup` recipe:

```just
build-windows:
    mkdir -p dist
    docker run --rm \
      -v "$(pwd)/windows:/work" \
      -v "$(pwd)/dist:/dist" \
      amake/innosetup \
      installer.iss /DAppVersion=0.0.0-dev
```

The full `justfile` target list after the change:

```
default, all, lint, lint-fix, typecheck, test, test-py, test-py-fast,
test-windows, test-deb, test-full, pre-commit, setup, build-windows
```

- [ ] **Step 2: Run `just build-windows` to verify the ISS compiles**

```bash
just build-windows
```

Expected: Docker pulls `amake/innosetup` (first run), compiles `installer.iss`, and writes `dist/code-devcontainer-setup.exe`.

Verify output file exists:

```bash
ls -lh dist/code-devcontainer-setup.exe
```

Expected: file present, non-zero size (typically 1–3 MB).

- [ ] **Step 3: Commit**

```bash
git add justfile
git commit -m "feat: add build-windows justfile recipe"
```

---

### Task 3: Update `release.yml` with Windows build steps

**Files:**
- Modify: `.github/workflows/release.yml`

Two new steps go between `Build .deb` and `Publish to PyPI`. The first step builds the installer; the second stages `open-devcontainer.ps1` into `dist/` so that `gh release create dist/*` picks up both Windows artifacts.

- [ ] **Step 1: Insert the two new steps in `release.yml`**

After the `Build .deb` step and before `Publish to PyPI`, add:

```yaml
      - name: Build Windows installer
        run: |
          mkdir -p dist
          docker run --rm \
            -v "${{ github.workspace }}/windows:/work" \
            -v "${{ github.workspace }}/dist:/dist" \
            amake/innosetup \
            installer.iss /DAppVersion=${{ steps.version.outputs.version }}

      - name: Stage PowerShell script
        run: cp windows/open-devcontainer.ps1 dist/
```

The full `jobs.release.steps` order after the change:

1. `actions/checkout@v4`
2. `astral-sh/setup-uv@v5`
3. Bump version
4. Get new version
5. Commit, tag, push
6. Build wheel and sdist
7. Build .deb
8. **Build Windows installer** ← new
9. **Stage PowerShell script** ← new
10. Publish to PyPI
11. Create GitHub release

- [ ] **Step 2: Commit**

```bash
git add .github/workflows/release.yml
git commit -m "ci: build Windows installer and stage PS1 in release workflow"
```

---

### Task 4: Update README Windows section

**Files:**
- Modify: `README.md`

Replace the current Windows section (lines 43–49) with the two-option block from the spec.

- [ ] **Step 1: Replace the Windows section in `README.md`**

Find and replace:

```markdown
## Windows — Explorer context menu

```powershell
.\windows\open-devcontainer.ps1          # install context menu entry
.\windows\open-devcontainer.ps1 -Uninstall  # remove it
```

No admin rights required. The script adds an `HKCU` registry entry.
```

Replace with:

```markdown
## Windows — Explorer context menu

**Option 1 — Installer (recommended)**
Download `code-devcontainer-setup.exe` from the [latest GitHub release](../../releases/latest)
and run it. No admin rights required.

**Option 2 — PowerShell script**
Download `open-devcontainer.ps1` from the same release, then:

    .\open-devcontainer.ps1          # install context menu entry
    .\open-devcontainer.ps1 -Uninstall  # remove it

No admin rights required. The script adds an `HKCU` registry entry.
```

- [ ] **Step 2: Commit**

```bash
git add README.md
git commit -m "docs: document Windows installer alongside PS1 option"
```
