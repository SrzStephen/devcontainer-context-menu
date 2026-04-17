#!/usr/bin/env bash
set -euo pipefail

# 1. CLI is on PATH and exits 0
command -v dcode
dcode --help

# 2. Extension file was installed to the expected location
test -f /usr/share/nautilus-python/extensions/code_devcontainer_nautilus.py

# 3. apt satisfied the python3-nautilus Depends: declaration
dpkg -s python3-nautilus | grep -q "^Status: install ok installed"

# 4. Extension module imports headlessly
python3 -c "
import gi
gi.require_version('Nautilus', '3.0')
from gi.repository import GObject, Nautilus
"

echo "All checks passed."
