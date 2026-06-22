#!/usr/bin/env bash
set -euo pipefail

# 1. CLI is on PATH and exits 0
command -v dcode
dcode --help
command -v dterm
dterm --help

# 2. Extension file was installed to the expected location
test -f /usr/share/nautilus-python/extensions/code_devcontainer_nautilus.py

# 3. apt satisfied the python3-nautilus Depends: declaration
dpkg -s python3-nautilus | grep -q "^Status: install ok installed"

# 4. Extension module imports headlessly
python3 -c "
import importlib.util
spec = importlib.util.spec_from_file_location(
    'code_devcontainer_nautilus',
    '/usr/share/nautilus-python/extensions/code_devcontainer_nautilus.py'
)
mod = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mod)
"

echo "All checks passed."
