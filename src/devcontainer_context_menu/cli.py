"""CLI entrypoints — dcode (GUI) and dterm (in-container shell)."""

from __future__ import annotations

from pathlib import Path

import typer

from devcontainer_context_menu.devcontainer import (
    open_devcontainer,
    open_devcontainer_terminal,
)

app = typer.Typer(help="Open a folder in a VS Code devcontainer.")
terminal_app = typer.Typer(help="Open a shell inside a folder's devcontainer.")


def _resolve_folder(path: Path | None) -> Path:
    """Default to cwd and validate the folder exists, else exit non-zero."""
    folder = path if path is not None else Path.cwd()
    if not folder.is_dir():
        typer.echo(f"Error: '{folder}' is not an existing directory.")
        raise typer.Exit(code=1)
    return folder


@app.command()
def main(
    path: Path = typer.Argument(  # noqa: B008
        default=None,
        help="Folder to open. Defaults to the current directory.",
    ),
) -> None:
    open_devcontainer(_resolve_folder(path))


@terminal_app.command()
def terminal(
    path: Path = typer.Argument(  # noqa: B008
        default=None,
        help="Folder whose devcontainer to open a shell in. Defaults to cwd.",
    ),
) -> None:
    open_devcontainer_terminal(_resolve_folder(path))


if __name__ == "__main__":
    app()
