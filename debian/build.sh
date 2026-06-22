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

PKG="$ROOT/debian/pkg"
DEB_OUT="$ROOT/debian/build/code-devcontainer_${VERSION}_all.deb"

# Clean staging area
rm -rf "$PKG"

# Directory structure
mkdir -p \
  "$PKG/DEBIAN" \
  "$PKG/usr/bin" \
  "$PKG/usr/lib/code-devcontainer" \
  "$PKG/usr/lib/python3/dist-packages" \
  "$PKG/usr/share/nautilus-python/extensions"

# Build wheel and install into a private directory to avoid conflicts with
# system packages (e.g. python3-click) that own files in dist-packages.
uv build
uv pip install --target "$PKG/usr/lib/code-devcontainer" dist/devcontainer_context_menu-"${VERSION}"-*.whl

# .pth file makes the private install visible to all system Python processes,
# including nautilus-python, without touching any system-owned paths.
echo "/usr/lib/code-devcontainer" > "$PKG/usr/lib/python3/dist-packages/code-devcontainer.pth"

# dcode wrapper
cat > "$PKG/usr/bin/dcode" << 'WRAPPER'
#!/bin/sh
exec python3 -m devcontainer_context_menu.cli "$@"
WRAPPER
chmod 0755 "$PKG/usr/bin/dcode"

# dterm wrapper (opens a shell in the container). Uses `python3 -c` (not `-m`)
# because the module's __main__ runs the GUI app(); the terminal command is the
# separate terminal_app, which must be imported and called directly.
cat > "$PKG/usr/bin/dterm" << 'WRAPPER'
#!/bin/sh
exec python3 -c "from devcontainer_context_menu.cli import terminal_app; terminal_app()" "$@"
WRAPPER
chmod 0755 "$PKG/usr/bin/dterm"

# Nautilus extension
cp "$ROOT/nautilus/code_devcontainer_nautilus.py" \
   "$PKG/usr/share/nautilus-python/extensions/"

# DEBIAN/control with version substituted
sed "s/<version>/$VERSION/" "$ROOT/debian/DEBIAN/control" > "$PKG/DEBIAN/control"

# Build the .deb
mkdir -p "$ROOT/debian/build"
dpkg-deb --build --root-owner-group "$PKG" "$DEB_OUT"
echo "Built: $DEB_OUT"
