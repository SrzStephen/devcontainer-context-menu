"""Core devcontainer operations."""

from __future__ import annotations

import json
import shlex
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


# Prefer an interactive login bash; fall back to sh when bash is absent in the
# image. Reused by both the inline launcher and the spawned-terminal command.
SHELL_SELECTION = "command -v bash >/dev/null 2>&1 && exec bash -l || exec sh -l"

_CLI_HINT = (
    "devcontainer CLI not found or container failed to start. "
    "Install '@devcontainers/cli' and check the config."
)


def build_terminal_shell_command(folder: Path) -> str:
    """Single-line shell command for a *spawned* terminal: bring the container up,
    exec a shell in it, and keep the window open if anything fails."""
    quoted = shlex.quote(str(folder))
    up = f"devcontainer up --workspace-folder {quoted}"
    exec_ = (
        f"devcontainer exec --workspace-folder {quoted} "
        f"/bin/sh -c {shlex.quote(SHELL_SELECTION)}"
    )
    hint = shlex.quote(_CLI_HINT)
    tail = f'{{ echo {hint}; printf "Press Enter to close..."; read _; }}'
    return f"{up} && {exec_} || {tail}"


def open_devcontainer_terminal(folder: Path) -> None:
    """Inline path for the CLI: the user is already in a terminal, so run with
    inherited stdio. Raises FileNotFoundError when the CLI is absent."""
    cli = resolve_devcontainer_cli()
    workspace = str(folder)
    subprocess.run([cli, "up", "--workspace-folder", workspace], check=True)
    subprocess.run(
        [cli, "exec", "--workspace-folder", workspace, "/bin/sh", "-c", SHELL_SELECTION]
    )


# Terminal emulators probed in order. x-terminal-emulator (Debian's configured
# default) is tried first. gnome-terminal needs "--" before the command; the rest
# (including x-terminal-emulator) take "-e".
_TERMINAL_EMULATORS: list[tuple[str, str]] = [
    ("x-terminal-emulator", "-e"),
    ("gnome-terminal", "--"),
    ("konsole", "-e"),
    ("xfce4-terminal", "-e"),
    ("xterm", "-e"),
]


def resolve_terminal_emulator() -> tuple[str, str] | None:
    """Return (terminal_path, exec_flag) for the first available emulator, else None."""
    for name, flag in _TERMINAL_EMULATORS:
        found = shutil.which(name)
        if found is not None:
            return found, flag
    return None


def build_terminal_spawn_argv(folder: Path) -> list[str] | None:
    """Full argv to spawn a terminal running the devcontainer shell command, or
    None when no terminal emulator is available."""
    resolved = resolve_terminal_emulator()
    if resolved is None:
        return None
    term, flag = resolved
    return [term, flag, "sh", "-c", build_terminal_shell_command(folder)]
