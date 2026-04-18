# Windows Installer Design Spec

**Date:** 2026-04-18
**Status:** Approved

## Overview

Add a Windows installer (`.exe`) and distribute the PowerShell script as release assets on the existing GitHub Release. The installer uses Inno Setup, cross-compiled on Linux via the `amake/innosetup` Docker image, so no Windows CI runner is needed. Both artifacts are uploaded alongside the wheel, sdist, and `.deb` by the existing release workflow.

---

## New Files

### `windows/installer.iss`

Inno Setup script. Version is injected at compile time via `/DAppVersion=`.

Key sections:

| Section | Purpose |
|---------|---------|
| `[Setup]` | App name, version, `PrivilegesRequired=lowest` (no admin), `OutputDir=/dist`, output filename `code-devcontainer-setup` |
| `[Files]` | Copy `open-devcontainer.ps1` → `{userappdata}\OpenInDevcontainer\open-devcontainer.ps1` |
| `[Registry]` | Write the four HKCU keys that the PS1's `Install-ContextMenu` function writes (see below) |
| `[UninstallDelete]` | Remove `{userappdata}\OpenInDevcontainer\` directory on uninstall |

Registry keys written (mirroring the PS1 exactly):

```
HKCU\Software\Classes\Directory\shell\OpenInDevcontainer
  (default) = "Open in Devcontainer"
  Icon      = "C:\Program Files\Microsoft VS Code\Code.exe,0"

HKCU\Software\Classes\Directory\shell\OpenInDevcontainer\command
  (default) = "powershell.exe -WindowStyle Hidden -NonInteractive -File
               "%APPDATA%\OpenInDevcontainer\open-devcontainer.ps1" -Open "%1""

HKCU\Software\Classes\Directory\Background\shell\OpenInDevcontainer
  (same label + icon)

HKCU\Software\Classes\Directory\Background\shell\OpenInDevcontainer\command
  (default) = same command but with "%V" instead of "%1"
```

Inno Setup automatically generates an uninstaller and registers it under:
```
HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\code-devcontainer_is1
```
This makes the app appear in Windows Settings → Apps → Installed apps.

---

## CI Changes (`release.yml`)

Two new steps added before the existing `gh release create` step:

### 1. Build Windows installer

```yaml
- name: Build Windows installer
  run: |
    docker run --rm \
      -v "${{ github.workspace }}/windows:/work" \
      -v "${{ github.workspace }}/dist:/dist" \
      amake/innosetup \
      installer.iss /DAppVersion=${{ steps.version.outputs.version }}
```

- Mounts `windows/` as the Inno Setup working directory so `installer.iss` can reference `open-devcontainer.ps1` via a relative path.
- Mounts `dist/` as output so `code-devcontainer-setup.exe` lands alongside the wheel, sdist, and `.deb`.

### 2. Stage PowerShell script

```yaml
- name: Stage PowerShell script
  run: cp windows/open-devcontainer.ps1 dist/
```

The existing `gh release create dist/*` step then uploads all four Windows + Python artifacts with no further changes.

---

## `justfile` addition

```just
build-windows:
    docker run --rm \
      -v "$(pwd)/windows:/work" \
      -v "$(pwd)/dist:/dist" \
      amake/innosetup \
      installer.iss /DAppVersion=0.0.0-dev
```

Allows local testing of the installer build without triggering a release.

---

## README changes

Update the **Windows — Explorer context menu** section to document both options:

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

---

## Release Assets (after this change)

| File | Description |
|------|-------------|
| `code_devcontainer-<ver>-py3-none-any.whl` | Python wheel (PyPI) |
| `code_devcontainer-<ver>.tar.gz` | Source dist (PyPI) |
| `code-devcontainer_<ver>_all.deb` | Debian package (Linux) |
| `code-devcontainer-setup.exe` | Windows installer (Inno Setup) |
| `open-devcontainer.ps1` | Windows PowerShell script |

---

## Out of Scope

- Code signing for the `.exe` (SmartScreen will warn on first run; acceptable for an open-source tool)
- Winget or Scoop packaging
- A standalone launcher `.exe` replacing the PowerShell `-Open` invocation
