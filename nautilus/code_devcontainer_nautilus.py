"""Nautilus extension — adds 'Open in Devcontainer' and 'Open in Devcontainer
Terminal' to the context menu."""

from __future__ import annotations

import subprocess
import urllib.parse
from pathlib import Path

import gi

for _v in ("4.1", "4.0", "3.0"):
    try:
        gi.require_version("Nautilus", _v)
        break
    except ValueError:
        continue
gi.require_version("GLib", "2.0")

from gi.repository import GLib, GObject, Nautilus  # noqa: E402

from devcontainer_context_menu.devcontainer import (  # noqa: E402
    build_terminal_spawn_argv,
    has_devcontainer_cli,
    has_devcontainer_config,
    open_devcontainer,
)

_LABEL = "Open in Devcontainer"
_TIP = "Open this folder in a VS Code devcontainer"
_TERM_LABEL = "Open in Devcontainer Terminal"
_TERM_TIP = "Open a shell inside this folder's devcontainer"


class DevcontainerMenuProvider(GObject.GObject, Nautilus.MenuProvider):
    @staticmethod
    def _uri_to_path(uri: str) -> Path:
        return Path(urllib.parse.unquote(GLib.filename_from_uri(uri)[0]))

    def _open(self, _menu: Nautilus.MenuItem, uri: str) -> None:
        open_devcontainer(self._uri_to_path(uri))

    def _open_terminal(self, _menu: Nautilus.MenuItem, uri: str) -> None:
        argv = build_terminal_spawn_argv(self._uri_to_path(uri))
        if argv is not None:
            subprocess.Popen(argv)

    def _items_for(self, path: Path, suffix: str) -> list[Nautilus.MenuItem]:
        if not has_devcontainer_config(path):
            return []
        items: list[Nautilus.MenuItem] = []
        open_item = Nautilus.MenuItem(
            name=f"DevcontainerMenuProvider::open{suffix}",
            label=_LABEL,
            tip=_TIP,
        )
        open_item.connect("activate", self._open, path.as_uri())
        items.append(open_item)
        # Terminal item only when the devcontainer CLI is available.
        if has_devcontainer_cli():
            term_item = Nautilus.MenuItem(
                name=f"DevcontainerMenuProvider::terminal{suffix}",
                label=_TERM_LABEL,
                tip=_TERM_TIP,
            )
            term_item.connect("activate", self._open_terminal, path.as_uri())
            items.append(term_item)
        return items

    def get_file_items(self, *args: object) -> list[Nautilus.MenuItem]:
        # Nautilus 4.x passes (files); Nautilus 3.x passes (window, files).
        files: list[Nautilus.FileInfo] = args[-1]  # type: ignore[assignment]
        if len(files) != 1 or not files[0].is_directory():
            return []
        return self._items_for(self._uri_to_path(files[0].get_uri()), "")

    def get_background_items(self, *args: object) -> list[Nautilus.MenuItem]:
        # Nautilus 4.x passes (folder); Nautilus 3.x passes (window, folder).
        current_folder: Nautilus.FileInfo = args[-1]  # type: ignore[assignment]
        return self._items_for(self._uri_to_path(current_folder.get_uri()), "_bg")
