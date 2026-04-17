"""Nautilus extension — adds 'Open in Devcontainer' to the context menu."""

from __future__ import annotations

import urllib.parse
from pathlib import Path

import gi

gi.require_version("Nautilus", "3.0")
gi.require_version("GLib", "2.0")

from gi.repository import GLib, GObject, Nautilus  # noqa: E402

from code_devcontainer.devcontainer import open_devcontainer  # noqa: E402

_LABEL = "Open in Devcontainer"
_TIP = "Open this folder in a VS Code devcontainer"


class DevcontainerMenuProvider(GObject.GObject, Nautilus.MenuProvider):
    def _open(self, _menu: Nautilus.MenuItem, uri: str) -> None:
        local_path = urllib.parse.unquote(GLib.filename_from_uri(uri)[0])
        open_devcontainer(Path(local_path))

    def get_file_items(
        self, files: list[Nautilus.FileInfo]
    ) -> list[Nautilus.MenuItem]:
        if len(files) != 1 or files[0].get_file_type() != Nautilus.FileType.DIRECTORY:
            return []
        uri = files[0].get_uri()
        item = Nautilus.MenuItem(
            name="DevcontainerMenuProvider::open",
            label=_LABEL,
            tip=_TIP,
        )
        item.connect("activate", self._open, uri)
        return [item]

    def get_background_items(
        self, current_folder: Nautilus.FileInfo
    ) -> list[Nautilus.MenuItem]:
        uri = current_folder.get_uri()
        item = Nautilus.MenuItem(
            name="DevcontainerMenuProvider::open_bg",
            label=_LABEL,
            tip=_TIP,
        )
        item.connect("activate", self._open, uri)
        return [item]
