# Codebase Split & CI Fix Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Move platform build outputs (`.deb`, `.exe`) out of `dist/` so PyPI publish stops choking on the Windows installer, and rename CI jobs to surface their component in the GitHub Actions dashboard.

**Architecture:** Four files change. `debian/build.sh` and `.gitignore` handle the Debian output path move. `release.yml` handles the Windows installer path move and the downstream release/publish steps. `ci.yml` gets job renames only. No logic changes anywhere.

**Tech Stack:** Bash, GitHub Actions YAML, InnoSetup (via Docker), `uv`, `dpkg-deb`

---

### Task 1: Fix `debian/build.sh` output paths

**Files:**
- Modify: `debian/build.sh`

- [ ] **Step 1: Change the staging dir and output path**

In `debian/build.sh`, replace lines 13–14:

```bash
PKG="$ROOT/pkg"
DEB_OUT="$ROOT/dist/code-devcontainer_${VERSION}_all.deb"
```

with:

```bash
PKG="$ROOT/debian/pkg"
DEB_OUT="$ROOT/debian/build/code-devcontainer_${VERSION}_all.deb"
```

- [ ] **Step 2: Replace the `mkdir -p "$ROOT/dist"` guard with the new output dir**

Find this block near the end of `debian/build.sh`:

```bash
# Build the .deb
mkdir -p "$ROOT/dist"
dpkg-deb --build --root-owner-group "$PKG" "$DEB_OUT"
```

Replace with:

```bash
# Build the .deb
mkdir -p "$ROOT/debian/build"
dpkg-deb --build --root-owner-group "$PKG" "$DEB_OUT"
```

- [ ] **Step 3: Verify the script runs and outputs to the right place**

```bash
bash debian/build.sh
ls debian/build/
```

Expected: `code-devcontainer_0.1.0_all.deb` (or whatever the current version is) appears in `debian/build/`. Nothing new in `dist/` (wheel/sdist from the internal `uv build` call are fine there).

- [ ] **Step 4: Commit**

```bash
git add debian/build.sh
git commit -m "build(deb): output to debian/build/ and stage in debian/pkg/"
```

---

### Task 2: Update `.gitignore`

**Files:**
- Modify: `.gitignore`

- [ ] **Step 1: Remove the old repo-root `pkg/` entries**

At the very bottom of `.gitignore`, remove these three lines:

```
pkg/DEBIAN/control
pkg/usr/bin/dcode
pkg/**
```

- [ ] **Step 2: Add the new build output dirs**

In their place, add:

```
debian/build/
debian/pkg/
windows/build/
```

- [ ] **Step 3: Verify git doesn't track the new build dirs**

```bash
git status
```

Expected: `debian/build/` and `debian/pkg/` do not appear as untracked (they were just created by Task 1's test run). If they show up, the `.gitignore` edit didn't land correctly — re-check the paths.

- [ ] **Step 4: Commit**

```bash
git add .gitignore
git commit -m "chore: ignore debian/build/, debian/pkg/, windows/build/"
```

---

### Task 3: Fix `release.yml` — Windows installer path, PyPI config, GitHub release glob

**Files:**
- Modify: `.github/workflows/release.yml`

- [ ] **Step 1: Fix the InnoSetup Docker volume mount**

Find the `Build Windows installer` step in `.github/workflows/release.yml`:

```yaml
      - name: Build Windows installer
        run: |
          mkdir -p dist
          chmod 777 dist
          docker run --rm \
            -v "${{ github.workspace }}/windows:/work" \
            -v "${{ github.workspace }}/dist:/dist" \
            amake/innosetup \
            installer.iss /DAppVersion=${{ steps.version.outputs.version }}
```

Replace with:

```yaml
      - name: Build Windows installer
        run: |
          mkdir -p windows/build
          chmod 777 windows/build
          docker run --rm \
            -v "${{ github.workspace }}/windows:/work" \
            -v "${{ github.workspace }}/windows/build:/dist" \
            amake/innosetup \
            installer.iss /DAppVersion=${{ steps.version.outputs.version }}
```

- [ ] **Step 2: Add `packages-dir` to the PyPI publish step**

Find:

```yaml
      - name: Publish to PyPI
        uses: pypa/gh-action-pypi-publish@release/v1
```

Replace with:

```yaml
      - name: Publish to PyPI
        uses: pypa/gh-action-pypi-publish@release/v1
        with:
          packages-dir: dist
```

- [ ] **Step 3: Fix the GitHub release artifact glob**

Find:

```yaml
      - name: Create GitHub release
        env:
          GH_TOKEN: ${{ secrets.GITHUB_TOKEN }}
        run: |
          gh release create "v${{ steps.version.outputs.version }}" dist/* \
            --title "v${{ steps.version.outputs.version }}" \
            --generate-notes
```

Replace with:

```yaml
      - name: Create GitHub release
        env:
          GH_TOKEN: ${{ secrets.GITHUB_TOKEN }}
        run: |
          gh release create "v${{ steps.version.outputs.version }}" \
            dist/* debian/build/*.deb windows/build/*.exe \
            --title "v${{ steps.version.outputs.version }}" \
            --generate-notes
```

- [ ] **Step 4: Verify YAML is valid**

```bash
python3 -c "import yaml; yaml.safe_load(open('.github/workflows/release.yml'))" && echo "OK"
```

Expected: `OK`

- [ ] **Step 5: Commit**

```bash
git add .github/workflows/release.yml
git commit -m "fix(release): route installer to windows/build/, fix PyPI publish + release globs"
```

---

### Task 4: Rename CI jobs in `ci.yml`

**Files:**
- Modify: `.github/workflows/ci.yml`

- [ ] **Step 1: Rename all six jobs**

In `.github/workflows/ci.yml`, make these six renames (job keys only — do not change `name:` display strings if they exist, and do not touch any other content):

| Find (job key) | Replace with |
|----------------|-------------|
| `lint:` | `python-lint:` |
| `typecheck:` | `python-typecheck:` |
| `test:` | `python-test:` |
| `test-rust:` | `windows-test:` |
| `build-windows-dll:` | `windows-build:` |
| `test-deb:` | `deb-test:` |

- [ ] **Step 2: Fix the `needs` reference in `deb-test`**

The `deb-test` job (formerly `test-deb`) has `needs: test`. Update it:

```yaml
  deb-test:
    runs-on: ubuntu-latest
    needs: python-test
```

- [ ] **Step 3: Verify YAML is valid**

```bash
python3 -c "import yaml; yaml.safe_load(open('.github/workflows/ci.yml'))" && echo "OK"
```

Expected: `OK`

- [ ] **Step 4: Commit**

```bash
git add .github/workflows/ci.yml
git commit -m "ci: prefix job names with component (python-*, windows-*, deb-*)"
```
