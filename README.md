# code-devcontainer

Open any folder as a VS Code devcontainer — from a context menu or the terminal.

## Install

```sh
pip install code-devcontainer
# or, using uvx (no install needed):
uvx code-devcontainer <path>
```

## Required folder structure

The **Open in Devcontainer** entry shows for *any* folder — selecting a single
directory, or right-clicking the background of an open folder. No special files
are needed for the menu item to appear.

For the folder to actually open as a working devcontainer, VS Code needs a
devcontainer config. Place it in either of these locations:

```
my-project/
├── .devcontainer/
│   └── devcontainer.json   # preferred
└── ...

# or, at the project root:

my-project/
├── devcontainer.json       # fallback
└── ...
```

The config is resolved in this order:
1. `.devcontainer/devcontainer.json`
2. `devcontainer.json`

If neither file exists, VS Code still opens the folder in Dev Containers mode and
prompts you to create a configuration.

`workspaceFolder` is read from the config when present; otherwise the container
defaults to `/workspaces/<folder-name>`.

A minimal `devcontainer.json`:

```jsonc
{
  "image": "mcr.microsoft.com/devcontainers/base:ubuntu"
}
```

## CLI

```sh
dcode              # opens the current directory
dcode ~/my-project # opens the specified directory
```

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

**Option 1 — Installer (recommended)**
Download `code-devcontainer-setup.exe` from the [latest GitHub release](../../releases/latest)
and run it. No admin rights required.

**Option 2 — PowerShell script**
Download `open-devcontainer.ps1` from the same release, then:

    .\open-devcontainer.ps1          # install context menu entry
    .\open-devcontainer.ps1 -Uninstall  # remove it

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
This bumps the version, publishes to PyPI, builds a `.deb` and Windows installer, and creates a GitHub release with all assets attached.
