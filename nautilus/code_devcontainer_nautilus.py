"""Nautilus extension — adds 'Open in Devcontainer' to the context menu."""

from __future__ import annotations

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
    has_devcontainer_config,
    open_devcontainer,
)

_LABEL = "Open in Devcontainer"
_TIP = "Open this folder in a VS Code devcontainer"


class DevcontainerMenuProvider(GObject.GObject, Nautilus.MenuProvider):
    @staticmethod
    def _uri_to_path(uri: str) -> Path:
        return Path(urllib.parse.unquote(GLib.filename_from_uri(uri)[0]))

    def _open(self, _menu: Nautilus.MenuItem, uri: str) -> None:
        open_devcontainer(self._uri_to_path(uri))

    def get_file_items(self, *args: object) -> list[Nautilus.MenuItem]:
        # Nautilus 4.x passes (files); Nautilus 3.x passes (window, files).
        files: list[Nautilus.FileInfo] = args[-1]  # type: ignore[assignment]
        if len(files) != 1 or not files[0].is_directory():
            return []
        uri = files[0].get_uri()
        if not has_devcontainer_config(self._uri_to_path(uri)):
            return []
        item = Nautilus.MenuItem(
            name="DevcontainerMenuProvider::open",
            label=_LABEL,
            tip=_TIP,
        )
        item.connect("activate", self._open, uri)
        return [item]

    def get_background_items(self, *args: object) -> list[Nautilus.MenuItem]:
        # Nautilus 4.x passes (folder); Nautilus 3.x passes (window, folder).
        current_folder: Nautilus.FileInfo = args[-1]  # type: ignore[assignment]
        uri = current_folder.get_uri()
        if not has_devcontainer_config(self._uri_to_path(uri)):
            return []
        item = Nautilus.MenuItem(
            name="DevcontainerMenuProvider::open_bg",
            label=_LABEL,
            tip=_TIP,
        )
        item.connect("activate", self._open, uri)
        return [item]
