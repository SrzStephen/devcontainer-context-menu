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
                while i + 1 < len(text) and not (text[i] == "*" and text[i + 1] == "/"):
                    i += 1
                i += 2
                continue
            else:
                result.append(c)
        i += 1
    return "".join(result)


def _config_candidates(folder: Path) -> list[Path]:
    return [
        folder / ".devcontainer" / "devcontainer.json",
        folder / "devcontainer.json",
    ]


def has_devcontainer_config(folder: Path) -> bool:
    """True if the folder contains a devcontainer config in a known location."""
    return any(path.exists() for path in _config_candidates(folder))


def get_container_workspace(folder: Path) -> str:
    candidates = _config_candidates(folder)
    for path in candidates:
        if not path.exists():
            continue
        try:
            raw = path.read_text(encoding="utf-8")
            data = json.loads(strip_jsonc_comments(raw))
            if "workspaceFolder" in data:
                return data["workspaceFolder"]
        except (json.JSONDecodeError, OSError):
            pass
        break  # found a file but no workspaceFolder key — stop searching
    return f"/workspaces/{folder.name}"


def build_folder_uri(folder: Path) -> str:
    hex_path = str(folder.resolve()).encode("utf-8").hex()
    workspace = get_container_workspace(folder)
    return f"vscode-remote://dev-container+{hex_path}{workspace}"


def open_devcontainer(folder: Path) -> None:
    code = shutil.which("code")
    if code is None:
        raise FileNotFoundError(
            "VS Code 'code' command not found in PATH. "
            "Install VS Code and ensure 'code' is in your PATH."
        )
    uri = build_folder_uri(folder)
    subprocess.Popen([code, "--folder-uri", uri])


def resolve_devcontainer_cli() -> str:
    """Path to the `devcontainer` executable, or raise with an install hint."""
    cli = shutil.which("devcontainer")
    if cli is None:
        raise FileNotFoundError(
            "'devcontainer' CLI not found in PATH. "
            "Install it with 'npm install -g @devcontainers/cli' "
            "and ensure 'devcontainer' is in your PATH."
        )
    return cli


def has_devcontainer_cli() -> bool:
    """Non-raising predicate: True if the `devcontainer` CLI is on PATH."""
    return shutil.which("devcontainer") is not None
