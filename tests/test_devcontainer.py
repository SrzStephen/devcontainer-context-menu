"""Tests for core devcontainer module."""

import json
import subprocess
from unittest.mock import patch

import pytest

from devcontainer_context_menu.devcontainer import (
    SHELL_SELECTION,
    build_folder_uri,
    get_container_workspace,
    has_devcontainer_config,
    open_devcontainer,
    open_devcontainer_terminal,
    strip_jsonc_comments,
)

# ── strip_jsonc_comments ──────────────────────────────────────────────────────


def test_strip_jsonc_plain_json():
    assert strip_jsonc_comments('{"a": 1}') == '{"a": 1}'


def test_strip_jsonc_line_comment():
    result = strip_jsonc_comments('// comment\n{"a": 1}')
    assert result == '\n{"a": 1}'


def test_strip_jsonc_block_comment():
    result = strip_jsonc_comments('/* comment */{"a": 1}')
    assert result == '{"a": 1}'


def test_strip_jsonc_inline_line_comment():
    result = strip_jsonc_comments('{"a": 1} // trailing')
    assert result == '{"a": 1} '


def test_strip_jsonc_url_in_string_not_stripped():
    text = '{"url": "http://example.com"}'
    assert strip_jsonc_comments(text) == text


def test_strip_jsonc_block_comment_markers_in_string_not_stripped():
    text = '{"key": "/* not a comment */"}'
    assert strip_jsonc_comments(text) == text


def test_strip_jsonc_escaped_quote_in_string():
    text = r'{"key": "value \"quoted\""}'
    assert strip_jsonc_comments(text) == text


def test_strip_jsonc_result_is_valid_json():
    text = '// header\n{"name": "test" /* , "unused": 1 */}'
    parsed = json.loads(strip_jsonc_comments(text))
    assert parsed == {"name": "test"}


# ── get_container_workspace ───────────────────────────────────────────────────


def test_workspace_no_config(tmp_path):
    assert get_container_workspace(tmp_path) == f"/workspaces/{tmp_path.name}"


def test_workspace_from_devcontainer_subdir(tmp_path):
    dc = tmp_path / ".devcontainer"
    dc.mkdir()
    (dc / "devcontainer.json").write_text('{"workspaceFolder": "/app"}')
    assert get_container_workspace(tmp_path) == "/app"


def test_workspace_from_root_json(tmp_path):
    (tmp_path / "devcontainer.json").write_text('{"workspaceFolder": "/myapp"}')
    assert get_container_workspace(tmp_path) == "/myapp"


def test_workspace_prefers_subdir_over_root(tmp_path):
    dc = tmp_path / ".devcontainer"
    dc.mkdir()
    (dc / "devcontainer.json").write_text('{"workspaceFolder": "/subdir"}')
    (tmp_path / "devcontainer.json").write_text('{"workspaceFolder": "/root"}')
    assert get_container_workspace(tmp_path) == "/subdir"


def test_workspace_no_workspace_folder_key(tmp_path):
    (tmp_path / "devcontainer.json").write_text('{"name": "mydev"}')
    assert get_container_workspace(tmp_path) == f"/workspaces/{tmp_path.name}"


def test_workspace_jsonc_comments_parsed(tmp_path):
    dc = tmp_path / ".devcontainer"
    dc.mkdir()
    (dc / "devcontainer.json").write_text('// header\n{"workspaceFolder": "/app"}')
    assert get_container_workspace(tmp_path) == "/app"


def test_workspace_malformed_json_falls_back(tmp_path):
    (tmp_path / "devcontainer.json").write_text("{not valid json")
    assert get_container_workspace(tmp_path) == f"/workspaces/{tmp_path.name}"


# ── has_devcontainer_config ───────────────────────────────────────────────────


def test_has_config_false_when_none(tmp_path):
    assert has_devcontainer_config(tmp_path) is False


def test_has_config_true_for_devcontainer_subdir(tmp_path):
    dc = tmp_path / ".devcontainer"
    dc.mkdir()
    (dc / "devcontainer.json").write_text("{}")
    assert has_devcontainer_config(tmp_path) is True


def test_has_config_true_for_root_json(tmp_path):
    (tmp_path / "devcontainer.json").write_text("{}")
    assert has_devcontainer_config(tmp_path) is True


# ── build_folder_uri ──────────────────────────────────────────────────────────


def test_build_folder_uri_format(tmp_path):
    uri = build_folder_uri(tmp_path)
    abs_path = str(tmp_path.resolve())
    expected_hex = abs_path.encode("utf-8").hex()
    assert (
        uri
        == f"vscode-remote://dev-container+{expected_hex}/workspaces/{tmp_path.name}"
    )


def test_build_folder_uri_uses_workspace_folder(tmp_path):
    (tmp_path / "devcontainer.json").write_text('{"workspaceFolder": "/custom"}')
    uri = build_folder_uri(tmp_path)
    assert uri.endswith("/custom")


# ── open_devcontainer ─────────────────────────────────────────────────────────


def test_open_devcontainer_raises_if_no_code(tmp_path):
    with (
        patch("devcontainer_context_menu.devcontainer.shutil.which", return_value=None),
        pytest.raises(FileNotFoundError, match="code.*not found"),
    ):
        open_devcontainer(tmp_path)


def test_open_devcontainer_calls_popen(tmp_path):
    with (
        patch(
            "devcontainer_context_menu.devcontainer.shutil.which",
            return_value="/usr/bin/code",
        ),
        patch("devcontainer_context_menu.devcontainer.subprocess.Popen") as mock_popen,
    ):
        open_devcontainer(tmp_path)

    mock_popen.assert_called_once()
    args = mock_popen.call_args[0][0]
    assert args[0] == "/usr/bin/code"
    assert args[1] == "--folder-uri"
    assert args[2].startswith("vscode-remote://dev-container+")


# ── devcontainer CLI resolution ───────────────────────────────────────────────


def test_resolve_devcontainer_cli_returns_path():
    with patch(
        "devcontainer_context_menu.devcontainer.shutil.which",
        return_value="/usr/bin/devcontainer",
    ):
        from devcontainer_context_menu.devcontainer import resolve_devcontainer_cli

        assert resolve_devcontainer_cli() == "/usr/bin/devcontainer"


def test_resolve_devcontainer_cli_raises_when_missing():
    from devcontainer_context_menu.devcontainer import resolve_devcontainer_cli

    with (
        patch("devcontainer_context_menu.devcontainer.shutil.which", return_value=None),
        pytest.raises(FileNotFoundError, match="devcontainer.*not found"),
    ):
        resolve_devcontainer_cli()


def test_has_devcontainer_cli_true_when_present():
    from devcontainer_context_menu.devcontainer import has_devcontainer_cli

    with patch(
        "devcontainer_context_menu.devcontainer.shutil.which",
        return_value="/usr/bin/devcontainer",
    ):
        assert has_devcontainer_cli() is True


def test_has_devcontainer_cli_false_when_absent():
    from devcontainer_context_menu.devcontainer import has_devcontainer_cli

    with patch(
        "devcontainer_context_menu.devcontainer.shutil.which", return_value=None
    ):
        assert has_devcontainer_cli() is False


# ── build_terminal_shell_command ──────────────────────────────────────────────


def test_build_terminal_shell_command_contains_up_exec_and_path(tmp_path):
    from devcontainer_context_menu.devcontainer import build_terminal_shell_command

    cmd = build_terminal_shell_command(tmp_path)
    assert "devcontainer up --workspace-folder" in cmd
    assert "devcontainer exec --workspace-folder" in cmd
    assert str(tmp_path) in cmd


def test_build_terminal_shell_command_has_bash_then_sh_selection(tmp_path):
    from devcontainer_context_menu.devcontainer import build_terminal_shell_command

    cmd = build_terminal_shell_command(tmp_path)
    assert "command -v bash" in cmd
    assert "exec bash -l" in cmd
    assert "exec sh -l" in cmd


def test_build_terminal_shell_command_keeps_window_open_on_failure(tmp_path):
    from devcontainer_context_menu.devcontainer import build_terminal_shell_command

    cmd = build_terminal_shell_command(tmp_path)
    # The error tail keeps a spawned terminal up so the user can read the error.
    assert "||" in cmd
    assert "read" in cmd


# ── open_devcontainer_terminal (inline) ───────────────────────────────────────


def test_open_devcontainer_terminal_raises_if_no_cli(tmp_path):
    with (
        patch("devcontainer_context_menu.devcontainer.shutil.which", return_value=None),
        pytest.raises(FileNotFoundError, match="devcontainer.*not found"),
    ):
        open_devcontainer_terminal(tmp_path)


def test_open_devcontainer_terminal_runs_up_then_exec(tmp_path):
    with (
        patch(
            "devcontainer_context_menu.devcontainer.shutil.which",
            return_value="/usr/bin/devcontainer",
        ),
        patch("devcontainer_context_menu.devcontainer.subprocess.run") as mock_run,
    ):
        open_devcontainer_terminal(tmp_path)

    assert mock_run.call_count == 2
    up_args = mock_run.call_args_list[0][0][0]
    exec_args = mock_run.call_args_list[1][0][0]
    assert up_args[:2] == ["/usr/bin/devcontainer", "up"]
    assert "--workspace-folder" in up_args
    assert str(tmp_path) in up_args
    assert exec_args[:2] == ["/usr/bin/devcontainer", "exec"]
    assert exec_args[-3:] == ["/bin/sh", "-c", SHELL_SELECTION]


def test_open_devcontainer_terminal_up_failure_propagates(tmp_path):
    # A failed `devcontainer up` (check=True) must raise and skip the exec.
    with (
        patch(
            "devcontainer_context_menu.devcontainer.shutil.which",
            return_value="/usr/bin/devcontainer",
        ),
        patch(
            "devcontainer_context_menu.devcontainer.subprocess.run",
            side_effect=subprocess.CalledProcessError(1, "devcontainer up"),
        ) as mock_run,
        pytest.raises(subprocess.CalledProcessError),
    ):
        open_devcontainer_terminal(tmp_path)

    # Only the `up` call ran; the exec was never reached.
    assert mock_run.call_count == 1


# ── terminal-emulator resolution ──────────────────────────────────────────────


def test_resolve_terminal_emulator_prefers_x_terminal_emulator():
    from devcontainer_context_menu.devcontainer import resolve_terminal_emulator

    # Everything is "present"; x-terminal-emulator must win, with the -e flag.
    with patch(
        "devcontainer_context_menu.devcontainer.shutil.which",
        side_effect=lambda name: f"/usr/bin/{name}",
    ):
        term, flag = resolve_terminal_emulator()
    assert term == "/usr/bin/x-terminal-emulator"
    assert flag == "-e"


def test_resolve_terminal_emulator_gnome_uses_double_dash():
    from devcontainer_context_menu.devcontainer import resolve_terminal_emulator

    # Only gnome-terminal present -> uses the "--" exec flag.
    def which(name):
        return "/usr/bin/gnome-terminal" if name == "gnome-terminal" else None

    with patch(
        "devcontainer_context_menu.devcontainer.shutil.which", side_effect=which
    ):
        term, flag = resolve_terminal_emulator()
    assert term == "/usr/bin/gnome-terminal"
    assert flag == "--"


def test_resolve_terminal_emulator_none_when_nothing_found():
    from devcontainer_context_menu.devcontainer import resolve_terminal_emulator

    with patch(
        "devcontainer_context_menu.devcontainer.shutil.which", return_value=None
    ):
        assert resolve_terminal_emulator() is None


def test_build_terminal_spawn_argv_assembles_full_command(tmp_path):
    from devcontainer_context_menu.devcontainer import build_terminal_spawn_argv

    def which(name):
        return "/usr/bin/xterm" if name == "xterm" else None

    with patch(
        "devcontainer_context_menu.devcontainer.shutil.which", side_effect=which
    ):
        argv = build_terminal_spawn_argv(tmp_path)

    assert argv[0] == "/usr/bin/xterm"
    assert argv[1] == "-e"
    assert argv[2] == "sh"
    assert argv[3] == "-c"
    assert "devcontainer up" in argv[4]


def test_build_terminal_spawn_argv_none_when_no_terminal(tmp_path):
    from devcontainer_context_menu.devcontainer import build_terminal_spawn_argv

    with patch(
        "devcontainer_context_menu.devcontainer.shutil.which", return_value=None
    ):
        assert build_terminal_spawn_argv(tmp_path) is None
