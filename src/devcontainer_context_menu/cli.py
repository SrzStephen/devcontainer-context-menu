"""CLI entrypoint — dcode command."""

from __future__ import annotations

from pathlib import Path

import typer

from devcontainer_context_menu.devcontainer import open_devcontainer

app = typer.Typer(help="Open a folder in a VS Code devcontainer.")


@app.command()
def main(
    path: Path = typer.Argument(  # noqa: B008
        default=None,
        help="Folder to open. Defaults to the current directory.",
    ),
) -> None:
    folder = path if path is not None else Path.cwd()
    if not folder.is_dir():
        typer.echo(f"Error: '{folder}' is not an existing directory.")
        raise typer.Exit(code=1)
    open_devcontainer(folder)


if __name__ == "__main__":
    app()
