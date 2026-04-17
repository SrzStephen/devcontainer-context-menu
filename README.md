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
