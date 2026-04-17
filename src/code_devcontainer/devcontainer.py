"""Core devcontainer operations."""

from __future__ import annotations

import json
import shutil
import subprocess
from pathlib import Path


def strip_jsonc_comments(text: str) -> str:
    result: list[str] = []
    i = 0
    in_string = False
    while i < len(text):
        c = text[i]
        if in_string:
            if c == "\\" and i + 1 < len(text):
                result.append(c)
                result.append(text[i + 1])
                i += 2
                continue
            if c == '"':
                in_string = False
            result.append(c)
        else:
            if c == '"':
                in_string = True
                result.append(c)
            elif c == "/" and i + 1 < len(text) and text[i + 1] == "/":
                while i < len(text) and text[i] != "\n":
                    i += 1
                continue
            elif c == "/" and i + 1 < len(text) and text[i + 1] == "*":
                i += 2
                while i + 1 < len(text) and not (
                    text[i] == "*" and text[i + 1] == "/"
                ):
                    i += 1
                i += 2
                continue
            else:
                result.append(c)
        i += 1
    return "".join(result)


def get_container_workspace(folder: Path) -> str:
    raise NotImplementedError


def build_folder_uri(folder: Path) -> str:
    raise NotImplementedError


def open_devcontainer(folder: Path) -> None:
    raise NotImplementedError
